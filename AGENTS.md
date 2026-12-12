<!-- [LAYER: UI] -->
# AGENTS.md — Operational Protocol for MEOW/ACC Studio

This repository implements the **5-layer Joyzoning backend architecture** from GALXAI alongside the split **Next.js static export frontend** (`frontend/`) and **Cloudflare Edge Worker** (`cloudflare/`).

## Architectural Zones

1. **`PLUMBING` (`src/plumbing/`)**: Stateless crypto (`sha256_hex`, `constant_time_eq`) and synchronization (`SharedState`, `StripedLocks`, `SlidingWindowRateLimiter`). Zero upward imports.
2. **`DOMAIN` (`src/domain/`)**: Pure structs, `StudioError`, and formal `I*` contracts (`IReleaseLedger`, `IObjectStore`, `IUpstreamReleaseClient`, `IRateLimitCoordinator`). Zero I/O.
3. **`INFRASTRUCTURE` (`src/infrastructure/`, `cloudflare/`, `Dockerfile`, `Cargo.toml`)**: `D1Ledger`, `R2ObjectStore`, `UpstreamReleaseClient`, `LocalRateLimitCoordinator`, and Cloudflare Worker + D1 migrations.
4. **`CORE` (`src/core/`, `src/lib.rs`)**: `StudioService` orchestrator and composition builders. Never imports `ui`.
5. **`UI` (`src/ui/`, `src/api.rs`, `src/main.rs`, `frontend/`, `tests/`)**: Axum HTTP router, static Next.js export server, CLI, and integration tests.

## Verification

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --no-deps -- -D warnings
cargo test
npm run verify:frontend
npm run verify:worker
```
