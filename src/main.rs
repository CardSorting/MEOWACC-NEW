// [LAYER: UI]
//! MEOW/ACC Studio binary entrypoint (`meowacc serve`, `meowacc smoke`).

use std::net::SocketAddr;
use std::path::PathBuf;

use meowacc::{
    api::build_router,
    build_production_studio,
    infrastructure::{
        resolve_heav3ns_workspaces_dir, sync_heav3ns_receipts_from_dir, sync_heav3ns_receipts_full,
    },
};

#[derive(Debug, Clone)]
struct ServeConfig {
    bind: String,
    data_dir: Option<PathBuf>,
    ui_dist_dir: Option<PathBuf>,
    use_mock: bool,
    local: bool,
}

fn parse_serve_config(args: &[String]) -> Result<ServeConfig, String> {
    let mut bind = std::env::var("MEOWACC_BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let mut data_dir = std::env::var("MEOWACC_DATA_DIR").ok().map(PathBuf::from);
    let mut ui_dist_dir = std::env::var("MEOWACC_UI_DIST_DIR")
        .ok()
        .map(PathBuf::from)
        .or_else(|| {
            let default = PathBuf::from("frontend/out");
            default.is_dir().then_some(default)
        });
    let mut use_mock = std::env::var("MEOWACC_MOCK").is_ok_and(|v| v == "1" || v == "true");
    let mut local = std::env::var("MEOWACC_LOCAL").is_ok_and(|v| v == "1" || v == "true");

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bind" => {
                i += 1;
                bind = args
                    .get(i)
                    .ok_or_else(|| "--bind requires a value".to_string())?
                    .clone();
            }
            "--data-dir" => {
                i += 1;
                data_dir = Some(PathBuf::from(
                    args.get(i)
                        .ok_or_else(|| "--data-dir requires a value".to_string())?,
                ));
            }
            "--ui-dist" => {
                i += 1;
                ui_dist_dir = Some(PathBuf::from(
                    args.get(i)
                        .ok_or_else(|| "--ui-dist requires a value".to_string())?,
                ));
            }
            "--mock" => use_mock = true,
            "--local" => local = true,
            other => return Err(format!("unknown flag '{other}'")),
        }
        i += 1;
    }

    Ok(ServeConfig {
        bind,
        data_dir,
        ui_dist_dir,
        use_mock,
        local,
    })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "serve" {
        let cfg = parse_serve_config(&args[2..]).map_err(|e| format!("config error: {e}"))?;
        meowacc::ui::rollout::validate_production_rollout_env(cfg.local, cfg.use_mock)
            .map_err(|e| format!("production rollout guard failed: {e}"))?;
        let studio = build_production_studio(
            cfg.data_dir.as_deref(),
            cfg.ui_dist_dir.as_deref(),
            cfg.use_mock,
        )?;
        // Cold-start hydration from Cloudflare D1 BEFORE accepting HTTP traffic so the very first
        // auth/session/billing request after a container restart sees persisted accounts & orgs,
        // and any local-only records created before D1 was enabled are automatically backfilled.
        match tokio::time::timeout(
            std::time::Duration::from_secs(10),
            studio.telemetry().hydrate_from_remote_d1(),
        )
        .await
        {
            Ok(Ok(rows)) => {
                let stats = studio.telemetry().d1_persistence_stats();
                if !stats.last_hydration_errors.is_empty() || !stats.last_backfill_errors.is_empty()
                {
                    eprintln!(
                        "[meowacc:startup] hydrated {} D1 rows with {} hydration error(s) and {} backfill error(s)",
                        rows,
                        stats.last_hydration_errors.len(),
                        stats.last_backfill_errors.len()
                    );
                } else if rows > 0 {
                    println!("[meowacc:startup] hydrated {rows} rows from Cloudflare D1");
                }
            }
            Ok(Err(err)) => {
                eprintln!("[meowacc:startup] Cloudflare D1 hydration failed: {err}");
            }
            Err(_) => {
                eprintln!("[meowacc:startup] Cloudflare D1 hydration timed out after 10s");
            }
        }
        // Cold-start bootstrap: if the container starts with an empty ephemeral ledger and bundled
        // verified GLXB v2 event shards exist under `ui_dist_dir/rankings/shards/events`, stream
        // them in O(single shard) memory BEFORE accepting HTTP traffic so `/api/market/v1/*` and
        // live SVG badges serve real verified HEAV3NS-MICRO telemetry from request #1.
        if let Some(ui_dir) = cfg.ui_dist_dir.as_deref() {
            let bundled_events_dir = ui_dir.join("rankings").join("shards").join("events");
            if bundled_events_dir.is_dir() && studio.telemetry().summary().total_turns == 0 {
                if let Ok(seed) = studio
                    .telemetry()
                    .ingest_sharded_jsonb_dir(&bundled_events_dir)
                {
                    if seed.accepted > 0 {
                        studio.telemetry().mark_bundled_seed_only(true);
                        let _ = studio
                            .telemetry()
                            .publish_curated_snapshot("bundled_glxb_seed");
                    }
                }
            }
        }
        let shutdown_studio = studio.clone();
        let scheduler_studio = studio.clone();
        let scheduler_handle = tokio::spawn(async move {
            let cadence_secs = scheduler_studio.telemetry().cadence_seconds();
            // Replay any unresolved D1 mirror batches left over in the local dead-letter journal.
            let _ = scheduler_studio
                .telemetry()
                .replay_unresolved_d1_mirrors()
                .await;
            // On startup, sync real HEAV3NS-MICRO receipts if present on disk and publish initial revision.
            if let Some(ws_dir) = resolve_heav3ns_workspaces_dir() {
                if let Ok(sync) =
                    sync_heav3ns_receipts_from_dir(&ws_dir, scheduler_studio.telemetry())
                {
                    if sync.accepted > 0 || sync.enriched > 0 {
                        let _ = scheduler_studio
                            .telemetry()
                            .publish_curated_snapshot("startup_heav3ns_sync");
                    }
                }
            }
            // If hydrated telemetry exists on startup without a published revision yet, publish immediately.
            let meta = scheduler_studio.telemetry().schedule_metadata();
            if meta.observed_turns > 0 && meta.revision == 0 {
                let _ = scheduler_studio
                    .telemetry()
                    .publish_curated_snapshot("startup_hydration");
            }
            let fast_sync_secs = std::env::var("MEOWACC_FAST_SYNC_SECS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(15)
                .clamp(5, cadence_secs.max(5));
            let mut fast_sync_tick =
                tokio::time::interval(std::time::Duration::from_secs(fast_sync_secs));
            fast_sync_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            fast_sync_tick.tick().await;

            let mut publish_tick =
                tokio::time::interval(std::time::Duration::from_secs(cadence_secs));
            publish_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            // Skip immediate tick at t=0 so scheduled publications align to the cadence window.
            publish_tick.tick().await;

            loop {
                tokio::select! {
                    _ = fast_sync_tick.tick() => {
                        if let Some(ws_dir) = resolve_heav3ns_workspaces_dir() {
                            if let Ok(sync) =
                                sync_heav3ns_receipts_from_dir(&ws_dir, scheduler_studio.telemetry())
                            {
                                if sync.accepted > 0 || sync.enriched > 0 {
                                    let _ = scheduler_studio
                                        .telemetry()
                                        .publish_curated_snapshot("fast_heav3ns_sync");
                                }
                            }
                        }
                    }
                    _ = publish_tick.tick() => {
                        let _ = scheduler_studio
                            .telemetry()
                            .replay_unresolved_d1_mirrors()
                            .await;
                        // Safe periodic D1 re-hydration when no local mirror writes are pending,
                        // so direct D1 SQL edits propagate automatically without clobbering writes.
                        let pre_stats = scheduler_studio.telemetry().d1_persistence_stats();
                        if pre_stats.d1_mirror_queue_depth == 0
                            && pre_stats.unresolved_mirror_count == 0
                        {
                            if let Err(err) = scheduler_studio
                                .telemetry()
                                .hydrate_from_remote_d1()
                                .await
                            {
                                eprintln!(
                                    "[meowacc:scheduler] periodic D1 re-hydration failed: {err}"
                                );
                            }
                        }
                        if let Some(ws_dir) = resolve_heav3ns_workspaces_dir() {
                            let _ = sync_heav3ns_receipts_from_dir(&ws_dir, scheduler_studio.telemetry());
                        }
                        let _ = scheduler_studio
                            .telemetry()
                            .publish_curated_snapshot("background_scheduler");
                    }
                }
            }
        });
        let app = build_router(studio);
        let addr: SocketAddr = cfg.bind.parse()?;
        let listener = tokio::net::TcpListener::bind(addr).await?;
        println!("meowacc listening on http://{addr}");
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal())
            .await?;
        scheduler_handle.abort();
        let _ = shutdown_studio
            .telemetry()
            .publish_curated_snapshot("graceful_shutdown");
        let _ = shutdown_studio
            .telemetry()
            .drain_d1_mirror_queue(std::time::Duration::from_secs(3))
            .await;
        let _ = shutdown_studio
            .telemetry()
            .drain_remote_r2(std::time::Duration::from_secs(3));
        return Ok(());
    }

    if args.len() > 1 && args[1] == "smoke" {
        let studio = build_production_studio(None, None, true)?;
        let snap = studio.health_snapshot();
        let (manifest, _) = studio.get_latest_manifest("heav3ns-code", "smoke").await?;
        println!(
            "smoke ok: service={} status={} catalog={} tag={}",
            snap.service,
            snap.status,
            snap.catalog_count,
            manifest
                .get("tag")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
        );
        return Ok(());
    }

    if args.len() > 1 && args[1] == "sync-heav3ns" {
        let mut ws_dir = resolve_heav3ns_workspaces_dir();
        let mut data_dir: Option<PathBuf> = None;
        let mut export_shards_dir: Option<PathBuf> = None;
        let mut event_shards: usize = 8;
        let mut i = 2;
        while i < args.len() {
            match args[i].as_str() {
                "--workspaces-dir" => {
                    i += 1;
                    ws_dir = args.get(i).map(PathBuf::from);
                }
                "--data-dir" => {
                    i += 1;
                    data_dir = args.get(i).map(PathBuf::from);
                }
                "--export-shards" | "--export-snapshot" => {
                    i += 1;
                    export_shards_dir = args.get(i).map(PathBuf::from);
                }
                "--event-shards" => {
                    i += 1;
                    if let Some(raw) = args.get(i) {
                        event_shards = raw
                            .parse::<usize>()
                            .map_err(|e| format!("invalid --event-shards '{raw}': {e}"))?;
                    }
                }
                other => return Err(format!("unknown sync-heav3ns flag '{other}'").into()),
            }
            i += 1;
        }
        let dir = ws_dir.ok_or(
            "HEAV3NS-MICRO workspaces directory not found (pass --workspaces-dir or set MEOWACC_HEAV3NS_WORKSPACES_DIR)",
        )?;
        let studio = build_production_studio(data_dir.as_deref(), None, true)?;
        let sync = sync_heav3ns_receipts_full(&dir, studio.telemetry())?;
        let published = studio
            .telemetry()
            .publish_curated_snapshot("heav3ns_micro_sync")?;
        println!(
            "sync-heav3ns ok: files={} parsed={} skipped_placeholders={} skipped_test_artifacts={} spool={} sha256_shards={} coalesced={} accepted={} enriched={} models={} rev=#{} elapsed={}ms",
            sync.receipt_files_scanned,
            sync.receipts_parsed,
            sync.skipped_placeholders,
            sync.skipped_test_artifacts,
            sync.spool_events_ingested,
            sync.glxb_shards_verified,
            sync.canonical_dedup_coalesced,
            sync.accepted,
            sync.enriched,
            published.observed_models,
            published.revision,
            sync.sync_duration_ms
        );
        if let Some(out_dir) = export_shards_dir {
            let manifest = studio
                .telemetry()
                .export_curated_sharded_jsonb(&out_dir, event_shards)?;
            println!(
                "exported GLXB v2 sharded JSONB bundle to {} ({} curated shards + {} event shards · {}B compressed / {}B raw · {:.2}x ratio)",
                out_dir.display(),
                manifest.curated_shards.len(),
                manifest.event_shards.len(),
                manifest.total_bytes,
                manifest.total_raw_bytes,
                manifest.compression_ratio
            );
        }
        return Ok(());
    }

    if args.len() > 1 && matches!(args[1].as_str(), "tiers" | "billing") {
        meowacc::ui::billing_cli::run_billing_cli(&args[2..]).await?;
        return Ok(());
    }

    println!("MEOW/ACC Studio Server");
    println!("Usage:");
    println!("  meowacc serve [--bind 0.0.0.0:8080] [--data-dir ./data] [--ui-dist ./frontend/out] [--local] [--mock]");
    println!("  meowacc sync-heav3ns [--workspaces-dir ~/.heav3ns/workspaces] [--export-shards ./frontend/public/rankings/shards] [--event-shards 8]");
    println!("  meowacc smoke");
    println!("  meowacc tiers [--json] [--check-stripe] [--probe]");
    println!("  meowacc billing status [--json] [--probe]");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
