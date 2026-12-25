# The worklet instantiates the raw, import-free Rust module directly.
$ErrorActionPreference = "Stop"
Push-Location (Join-Path $PSScriptRoot "../..")
try {
    cargo build --locked --release --target wasm32-unknown-unknown -p aetherwave-audio --target-dir target
    if ($LASTEXITCODE -ne 0) { throw "Audio WASM build failed" }

    $package = "assets/audio/pkg"
    New-Item -ItemType Directory -Path $package -Force | Out-Null
    Copy-Item -LiteralPath "target/wasm32-unknown-unknown/release/aetherwave_audio.wasm" `
        -Destination "$package/aetherwave_audio_bg.wasm"
} finally {
    Pop-Location
}
