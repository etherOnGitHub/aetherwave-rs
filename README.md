# AETHERWAVE.

A Rust-native personal website exploring server-rendered Leptos, WebAssembly, and procedural GPU graphics. Visual language: editorial black/white, asymmetric electric-blue and analogue-red bands.

> **Status:** Sprint 01 foundation scaffold. SSR, PostgreSQL migration and initial CSS are implemented in source. WebAssembly hydration, wgpu canvas wiring, database-backed content rendering, and authentication/CMS are **not yet connected**. Build checks have not yet been confirmed passing.

## Local development (PowerShell)

Prerequisites: stable Rust, Docker Desktop with Compose.

```powershell
git clone https://github.com/etherOnGitHub/aetherwave-rs.git
Set-Location aetherwave-rs
Copy-Item .env.example .env
docker compose up -d postgres

# Load the database URL for this PowerShell session.
$env:DATABASE_URL = "postgres://aetherwave:local_only_change_me@127.0.0.1:5432/aetherwave"
$env:RUST_LOG = "info"
cargo run -p aetherwave-server
```

Visit http://127.0.0.1:3000 and http://127.0.0.1:3000/health.

The example password is for **local development only**. Configure unique credentials and secret management for deployment.

## Checks

```powershell
cargo check --workspace
cargo test --workspace
cargo fmt --all
```

## Source layout

- `crates/server`: Axum server and Leptos server-side rendering
- `crates/frontend`: Semantic Leptos component tree, hydration entry prepared
- `crates/database`: SQLx PostgreSQL pool and migrations
- `crates/renderer`: Deferred GPU boundary, shader placeholder
- `styles`: Responsive, system-theme-aware visual design
- `docs/architecture.md`: Architecture and outstanding engineering work

No hand-authored application JavaScript. The eventual WASM build will require generated browser bindings. The initial HTML is deliberately meaningful without WebAssembly or graphics.
