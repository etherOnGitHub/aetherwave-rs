# Aetherwave architecture

## Initial load contract
Server-rendered semantic HTML is the mandatory entry point. The Rust/WASM renderer is optional and must not delay text, navigation, or accessibility.

## Runtime boundaries
- Native Rust: Axum HTTP, Leptos SSR, SQLx + PostgreSQL.
- Browser Rust/WASM owns Leptos hydration and the optional GPU renderer.
- The browser audio context loads a separate Rust WASM instance in the AudioWorklet. The processor owns the harmonic runtime, instruments and buffers.
- CSS supplies system colour preferences and responsive layout.

## Audio

The frontend sends control messages through a MessagePort. The worklet validates and acknowledges them, dispatches ABI calls and copies the returned channel views to the browser's output. The Rust processor advances harmony once after all instruments consume a frame. The [DSP decision log](dsp.md) records the musical policy, processing rates, test procedures and measured limits.

## Security
The database is private to the server. Never compile database credentials into WASM or expose admin endpoints without authentication. The compose file uses local-development credentials only.

## Performance measurement
Measure real builds, compressed assets and browser Web Vitals before assigning numeric pass/fail performance budgets. No claims of Lighthouse 100 or sub-second LCP are made at this stage.

## Open work
Mobile audio profiling, sustained deadline monitoring and validation of future modulation bandwidth remain open.
