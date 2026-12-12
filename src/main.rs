// [LAYER: UI]
//! MEOW/ACC Studio binary entrypoint (`meowacc serve`, `meowacc smoke`).

use std::net::SocketAddr;
use std::path::PathBuf;

use meowacc::{api::build_router, build_production_studio};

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
        let shutdown_studio = studio.clone();
        let app = build_router(studio);
        let addr: SocketAddr = cfg.bind.parse()?;
        let listener = tokio::net::TcpListener::bind(addr).await?;
        println!("meowacc listening on http://{addr}");
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal())
            .await?;
        let _ = shutdown_studio.telemetry().flush_all();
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

    if args.len() > 1 && matches!(args[1].as_str(), "tiers" | "billing") {
        meowacc::ui::billing_cli::run_billing_cli(&args[2..]).await?;
        return Ok(());
    }

    println!("MEOW/ACC Studio Server");
    println!("Usage:");
    println!("  meowacc serve [--bind 0.0.0.0:8080] [--data-dir ./data] [--ui-dist ./frontend/out] [--local] [--mock]");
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
