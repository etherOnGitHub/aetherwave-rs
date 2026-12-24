# Architecture decision record: Sprint 01

## Initial load contract
Server-rendered semantic HTML is the mandatory entry point. The Rust/WASM renderer is optional and must not delay text, navigation, or accessibility.

## Runtime boundaries
- Native Rust: Axum HTTP, Leptos SSR, SQLx + PostgreSQL.
- Browser Rust/WASM (next increment): Leptos hydration and interactive state.
- Browser GPU (next increment): wgpu/WGSL renderer activated independently, after the document is usable.
- CSS: system colour preferences, responsive layout, asymmetric colour bands.

## Why no wgpu dependency yet?
Sprint 01 takes an HTML performance baseline before introducing a potentially large GPU/WASM bundle. The renderer crate and first shader are present, but the renderer is NOT wired to a canvas yet.

## Security
The database is private to the server. Never compile database credentials into WASM or expose admin endpoints without authentication. The compose file uses local-development credentials only.

## Performance measurement
Measure real builds, compressed assets and browser Web Vitals before assigning numeric pass/fail performance budgets. No claims of Lighthouse 100 or sub-second LCP are made at this stage.

## Next implementation increment
1. Integrate cargo-leptos bundling, hydration and asset hashing.
2. Introduce a separate, lazy-loaded wgpu WebAssembly bundle.
3. Query published projects through a read-only server data layer; implement an authenticated CMS separately.
4. Add caching, performance tests and continuous integration.
