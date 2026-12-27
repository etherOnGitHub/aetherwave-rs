# AETHERWAVE.

A Rust-native personal website exploring server-rendered Leptos, WebAssembly, and procedural GPU graphics. Visual language: editorial black/white, asymmetric electric-blue and analogue-red bands.

The site combines Leptos server rendering and hydration with a GPU renderer and an opt-in stereo instrument. [Sprint 02R](docs/dsp.md) covers the DSP architecture, register policy, measurements and browser checks.

## Local development (PowerShell)

Install stable Rust and the wasm32-unknown-unknown target. Docker Compose is optional for local PostgreSQL.

```powershell
git clone https://github.com/etherOnGitHub/aetherwave-rs.git
Set-Location aetherwave-rs
Copy-Item .env.example .env
# Optional PostgreSQL setup. Skip both steps for static mode.
docker compose up -d postgres

# Load the database URL for this PowerShell session.
$env:DATABASE_URL = "postgres://aetherwave:local_only_change_me@127.0.0.1:5432/aetherwave"
$env:RUST_LOG = "info"
./tools/audio/build.ps1
cargo run -p aetherwave-server
```

With `DATABASE_URL` set, startup connects and applies migrations before listening. Use a disposable database for `AETHERWAVE_TEST_DATABASE_URL` because tests also apply migrations. `/health` checks liveness. `/ready` returns 503 if configured PostgreSQL fails a two-second probe.

The server command supplies SSR. Build the hydration bundle separately with cargo-leptos for interactive controls. The audio smoke test below works independently of the site and PostgreSQL.

Visit http://127.0.0.1:3000 and http://127.0.0.1:3000/health.

The example password is for **local development only**. Configure unique credentials and secret management for deployment.

## Checks

```powershell
cargo check --workspace
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Audio development

From the workspace root with stable Rust, the WASM target and Node.js installed:

```powershell
./tools/audio/build.ps1
node tools/audio/verify.mjs
node tools/audio/serve.mjs
```

Open http://127.0.0.1:49217/ for the browser benchmark and optional one-second playback. The server stops after five minutes. Rebuild after changing audio, DSP or harmony. Generated binaries stay out of Git.

## Source layout

- `crates/server` serves HTML, CSS and browser assets.
- `crates/frontend` owns Leptos components and browser audio lifecycle.
- `crates/harmony` owns pitch identities, scale changes and glides.
- `crates/dsp` supplies phase, spectra, waveform tables and control primitives.
- `crates/audio` owns instruments, rendering and the WASM ABI.
- `assets/audio/spectral-worklet.js` bridges Web Audio and Rust.
- `crates/renderer` and `crates/waves` contain rendering and procedural waveform code.
- `crates/database` contains database access and migrations.

See [architecture](docs/architecture.md) for runtime boundaries.
