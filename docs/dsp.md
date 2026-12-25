# Sprint 02R engineering record

Baseline commit `bad6123` includes the original drone. The first measurement used the matching working-tree sources before they were committed. All timings below are observations on a Windows i7-13700K with Rust 1.101.0. They are unsuitable as cross-device guarantees.

## Signal path and ownership

Leptos creates an AudioContext on user interaction and loads the module from `/audio/pkg/aetherwave_audio_bg.wasm`. Axum serves that file and the worklet under `/audio`. Each worklet owns one module instance, a boxed processor handle and two output pointers. The existing ABI, status codes, command messages, acknowledgements, mono downmix and destruction protocol are unchanged. Never use a handle after destruction.

The processor consumes commands between render calls. Each frame reads the current harmonic frequencies, generates the drone, applies texture and smoothed gain, writes stereo output and advances harmony once. The output arrays hold up to 2,048 frames each. Longer requests fail before advancing any state.

- **Event rate** covers registry planning, pitch assignment, register choice and trajectory coefficients. The worklet dispatches commands on the audio thread, so this work still has to be bounded.
- **Control rate** covers the three slow texture oscillators. The clock ticks immediately and then every nearest integer to sample rate divided by 750, with a minimum division of one. Each tick computes the following endpoint. A linear ramp fills the interval and survives block boundaries.
- **Audio rate** covers the shared pitch trajectories, four shared spectral drift phases, 35 independent fundamental phases, interpolation, gain smoothing and stereo mixing.

The DSP crate depends only on the Rust standard library. The audio crate owns instrument policy. The waves crate remains available for visual definitions and as an independent development reference. No new third-party packages are required.

## Decisions by cycle

| Cycle | Implementation and reason | Verification and trade-off |
|---|---|---|
| 01 | Profile the original processor and capture four seconds of stereo output at gain 0.1. | Baseline 88 tests. The original forward walk failed at step 455. |
| 01A | In `harmony/src/runtime.rs`, retain pitch-class assignment and select an absolute octave from MIDI 54 through 77. Resolve each destination before committing any change. | The old code failed the new test at step 49. Both directions now complete 10,000 steps. An edge can require an 11-semitone glide. |
| 02 | In `dsp/src/phase.rs`, one cycle spans the unsigned 64-bit integer range. Use wrapping addition and multiplication for signed drift and integer harmonics. | Check reverse wrapping, tiny steps and a one-day phase jump. Fixed point costs an extra conversion on retunes but makes indexing cheap. |
| 03 | In `table.rs`, cache one 4,096-sample sine table per module instance during construction. Use the high bits as an index and the next 24 as a linear interpolation fraction. | Test negative phase, the wrap seam and peak error. Larger tables gave little additional benefit for this spectrum. |
| 04 | In `spectral.rs`, a fixed array holds harmonic indices, amplitudes and phase offsets. Cache detuned gains per voice. | A dense four-element loop keeps every partial independently controllable. Sparse masks remain unmeasured and deferred. |
| 05 | In `wavetable.rs`, compile immutable octave bands at setup. Preserve levels or normalise the whole bank by one peak. | Static waveform tests cover phase, band transitions, normalisation and cancellation when morphing opposing phases. |
| 06 | Compare direct f64 additive synthesis, interpolated sine lookup and a compiled static waveform. | Direct synthesis supplies the numerical reference. The evolving drone needs independent partial phases, so it uses additive lookup. |
| 07 | Fade each additive component above 90% of Nyquist. Crossfade compiled bands before their highest allowed harmonic reaches Nyquist. | A two-bin spectral test checks the 3 kHz fundamental and its tenth harmonic folded to 18 kHz at 48 kHz. A band can lose lower partials early because it fades a group together. |
| 08 | `control.rs` supplies the sample clock divider, interruptible ramps and exponential smoothing. `audio/src/texture.rs` schedules slow modulation. | Test uneven blocks, time constants and texture error at 44.1, 48 and 96 kHz. The master gain keeps its 30 ms time constant. |
| 09 | `audio/src/pool.rs` holds 1–64 preallocated slots, an active mask and per-slot generations. Allocate the lowest free slot and return None when full. | Tests cover attack, release, capacity, stale handles and silent slots. A release holds its slot until the fade ends. IDs are local to their originating pool. Use real-time-safe voice destructors. |
| 10 | `drone.rs`, `unison.rs`, `voice.rs` and `processor.rs` share a spectrum and four drift phases across seven groups of five voices. | Preserve pitch IDs, octave ratio, detune, stereo gains, starting phases and weights. Compare against the original ribbon and an analytic waveform. |
| 11 | Add profiling examples, ABI checks, local browser tests and CI gates. | 110 local tests pass. The browser test exercises the actual worklet independently of the website. Mobile and sustained device monitoring remain open. |

### Register choice

For a target pitch class, let the lower candidate frequency be f. Its other candidate is 2f. The halfway point in **cents** is their geometric mean, f times the square root of two. The runtime compares the instantaneous audible pitch to that midpoint. At the midpoint the comparison selects the upper candidate. The register is a musical default, independent of the trajectory validator's 1–20,000 Hz safety limits.

An incoming glide keeps its pitch ID. During interruption, an already moving shared lane keeps its destination and adopts the new duration. A stationary shared lane is untouched. Only departing lanes receive new register choices. The existing bitmask assignment still optimises pitch-class distances. It does not optimise the final octave choices jointly.

To join an existing glide, obtain the lane with `harmony.resolve(pitch)` and construct `DroneVoice::follow` with that ID. To request a stable pitch, filter resolved IDs with `!harmony.is_moving(id)`. A newly triggered voice owns its phase, detune and octave. It reads the same runtime as other instruments. Adding another instrument requires no interpolation in its voice code.

### Signal units and limits

```rust
let step = detuned_hz / sample_rate;
let partial_step = step * harmonic + drift_hz / sample_rate;
let gain = amplitude * band_gain(partial_step);
```

Both steps are in cycles per sample. Use finite positive sample rates and frequencies. Standalone setters ignore non-positive or non-finite retunes. An oscillator can retain a wrapped phase above Nyquist, so always derive gains from the unwrapped step. The gain is unity through 0.45 cycles per sample, then follows a cubic smoothstep to zero at 0.5. A fixed phase offset changes the starting waveform without changing its frequency.

The supported modulation is linear signed drift and smooth fundamental glides. Recompute gains when rates change. Fast nonlinear phase modulation, abrupt changes and arbitrary FM sidebands need separate bandwidth analysis. Linear interpolation can leave small spectral images. Neither lookup nor band limiting promises zero alias energy for arbitrary input.

The original angular speeds are 0.4, −0.15, 0.125 and −0.0875 radians per second on harmonics 3, 1, 6 and 10. Divide by 2π before converting to cycles per sample. The corresponding amplitudes are 0.0525, 0.0225, 0.195 and 0.065. The processor uses `Drone::render`. Legacy explicit-time methods remain available for callers that supply elapsed seconds. Use one time source consistently.

Create tables before rendering. Lengths must be powers of two, and a compiled table requires more than twice its highest harmonic in entries. The bank allocates one table per band during compilation. Sharing a borrowed immutable bank avoids per-voice copies. Morph at a common phase, with compatible level policies. Opposed phases can cancel. The drone never compiles a bank in the worklet render loop.

## Reproduction

Run these commands from the workspace root. Node.js is only needed for the ABI and browser tools. The PowerShell build script copies the raw, import-free release module to the path already used by the frontend.

```powershell
cargo fmt --all -- --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo check --locked --workspace
cargo build --locked --workspace
cargo check --locked -p aetherwave-audio --target wasm32-unknown-unknown
cargo check --locked -p aetherwave-frontend --features hydrate --target wasm32-unknown-unknown
./tools/audio/build.ps1
node tools/audio/verify.mjs
cargo run --locked --release -p aetherwave-dsp --example compare
cargo run --locked --release -p aetherwave-audio --example profile
node tools/audio/serve.mjs
```

Open http://127.0.0.1:49217/ within five minutes. The page times direct main-thread WASM calls, waits for both worklet command acknowledgements, then renders four seconds offline. Use the live button to check nonzero audio and the destroy response. Acknowledgements must arrive before starting offline rendering because a fast render can finish before queued commands are applied.

The Node check renders C Ionian at 48 kHz, requests a two-second fifth at one second, interrupts with a one-second reverse fifth at two seconds, then finishes at four seconds. It compares block sizes 1, 64, 127, 128, 256, 512 and 2,048 byte for byte, checks memory and pointer stability and tests ABI status values. To measure error and produce a matching WAV, supply the original 56-byte-header stereo float fixture as the first argument and add `--capture`. The output is `target/drone-02r.wav`. No generated audio or binaries are versioned.

## Measurements

Release profiling uses 500 warm-up blocks, 3,000 timed blocks, black-box barriers and a counting allocator confined to the profiling executable. It verifies that a known allocation is detected and fails on a measured render allocation. Active uses one 60-second glide. Interrupted alternates fifth directions every block including command planning. All measured native cases recorded zero allocations.

Native times in microseconds per 128 frames at 48 kHz. The final run includes two unusually long observations. Three additional runs follow below.

| Scenario | Original median | New mean | New median | P95 | P99 | Max |
|---|---:|---:|---:|---:|---:|---:|
| Spectral voice, explicit time | 2.4 | 2.22 | 2.1 | 2.2 | 2.7 | 70.3 |
| Unison | 15.1 | 4.28 | 4.1 | 4.2 | 5.4 | 78.8 |
| Drone | 115.4 | 19.81 | 18.9 | 23.9 | 41.0 | 126.1 |
| Stationary processor | 121.0 | 24.08 | 18.6 | 28.6 | 58.8 | 9206.7 |
| Active glide | 121.6 | 23.06 | 19.7 | 20.0 | 39.3 | 8592.0 |
| Interrupted | 121.1 | 23.44 | 22.7 | 23.6 | 37.8 | 153.5 |

Stationary repeat means were 19.33, 18.79 and 19.22 µs. All three medians were 18.6 µs. Across those repeats the largest 48 kHz/128 processor time was 219.7 µs. The original two long observations exceed the 2,667 µs deadline. Wall-clock timing alone cannot attribute them to rendering or scheduling. The benchmark is a normal desktop process. No deadline guarantee follows from it.

Divide processing time by the block interval for the real-time factor. The median native processor used 0.70% of the interval and the median drone 0.71% in independent measurements. At 96 kHz the processor median was 18.6 µs, about 1.40%. At 48 kHz stationary medians for 64, 256 and 512 frames were 9.3, 37.2 and 74.4 µs. Two and four independent processors took 37.2 and 74.5 µs at 128 frames.

Native processor size grew from 19,488 to 19,792 bytes, including 16,384 bytes of channel storage. Drone size grew from 2,772 to 3,016 bytes. Each spectral voice fell from 68 to 64 bytes. The shared sine table adds 16 KiB per native process or WASM instance outside the processor. Whole-process memory and JS allocations were not profiled.

### Synthesis comparisons

Median of seven million-sample runs, reported per sample. The fixed-point increment is precomputed in this comparison. Retune costs are covered by the processor benchmark. Native f64 floor wrapping took 2.66 ns, positive conditional wrapping 1.92 ns, f32 floor wrapping 2.68 ns and u64 wrapping with phase conversion 0.51 ns.

| Sine entries | Bytes | Peak error across 65,536 phases | Lookup ns |
|---:|---:|---:|---:|
| 1,024 | 4,096 | 4.74e-6 | 0.70 |
| 4,096 | 16,384 | 3.52e-7 | 0.70 |
| 16,384 | 65,536 | 7.53e-8 | 0.74 |

For the same static four-partial spectrum, direct additive took 17.21 ns, sine lookup 2.85 ns and a compiled table 1.33 ns. A compiled static table cannot reproduce independent phase drift. Full browser comparisons cover the original direct engine and the migrated engine. The individual table sizes and static backend were microbenchmarked only on native.

### Browser and audio results

In-app browser main-thread WASM medians fell from 135 to 30 µs stationary, 140 to 30 µs during a glide and 140 to 35 µs under interruption. The successful playback run measured stationary mean 38.10 µs, P95 65 µs, P99 85 µs and maximum 130 µs. Offline stereo worklet rendering took 56.21 ms for four seconds, previously 223.98 ms. Live output was nonzero with successful gain, fifth and destroy acknowledgements. These checks do not measure real-time callback percentiles, physical speakers, mobile Safari or the full site under GPU load.

The four-second WASM reference comparison measured RMS 0.00194537 versus 0.00194510 originally, peak absolute error 0.00045835, RMS error 0.00007061 and signal-to-error ratio 28.80 dB. Fixed-point accumulation, control interpolation and gain coefficients change sample values. The compatibility test allows 2e-6 at matching phase against the old ribbon. A separate four-second 220 Hz analytic test limits absolute error to 2e-7. The original capture is a diagnostic comparison, not a bit-exact output contract.

## Next validation

Run a sustained device test with graphics active and record missed callbacks. Listen to the boundary glide before settling on the musical register for additional instruments. Profile sparse spectra, higher-order interpolation or SIMD only when future workloads justify them.
