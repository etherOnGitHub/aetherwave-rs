//! Run with cargo run --release -p aetherwave-dsp --example compare
use aetherwave_dsp::{
    Modulation, Normalisation, Partial, Phase, Spectrum, Table, Wavetable, shared_sine,
};
use std::{f64::consts::TAU, hint::black_box, time::Instant};

fn measure(name: &str, mut sample: impl FnMut() -> f64) {
    let mut runs = [0.0; 7];
    for run in &mut runs {
        let start = Instant::now();
        for _ in 0..1_000_000 {
            black_box(sample());
        }
        *run = start.elapsed().as_secs_f64() * 1000.;
    }
    runs.sort_by(f64::total_cmp);
    println!("{name}: {:.2} ns/sample", runs[3]);
}

fn resolution<const N: usize>() {
    let table = Table::<N>::sine();
    let peak = (0..65536)
        .map(|i| {
            let p = i as f64 / 65536.;
            (f64::from(table.sample(p)) - (p * TAU).sin()).abs()
        })
        .fold(0.0, f64::max);
    println!("{N} entries, {} bytes, peak {peak:e}", size_of_val(&table));
    let mut phase = Phase::default();
    measure("linear", || {
        phase.advance(Phase::new(0.0091));
        table.lookup(phase).into()
    });
}

fn main() {
    let step = black_box(440f64 / 48000.);
    let mut p = 0.0;
    measure("f64 floor", || {
        p += step;
        p -= p.floor();
        p
    });
    let mut value = 0.0;
    measure("f64 positive wrap", || {
        value += step;
        if value >= 1. {
            value -= 1.
        }
        value
    });
    let mut small = 0f32;
    measure("f32 floor", || {
        small += step as f32;
        small -= small.floor();
        small.into()
    });
    let mut fixed = 0u64;
    let scale = 18446744073709551616.0;
    let delta = (step * scale) as u64;
    measure("u64 fixed to cycles", || {
        fixed = fixed.wrapping_add(delta);
        fixed as f64 / scale
    });
    measure("direct sine", || {
        p += 0.0091;
        p -= p.floor();
        (p * TAU).sin()
    });
    resolution::<1024>();
    resolution::<4096>();
    resolution::<16384>();

    // The same static spectrum, phase and fundamental across all backends.
    let spectrum = Spectrum::new(
        [(3, 0.0525), (1, 0.0225), (6, 0.195), (10, 0.065)]
            .map(|(h, a)| Partial::new(h, a, Phase::default())),
    );
    let bank = Wavetable::<4096>::compile(&spectrum, Normalisation::Preserve);
    let motion = [Modulation::default(); 4];
    let gains = spectrum.gains(step, &motion);
    let sine = shared_sine();
    let mut phase = Phase::default();
    let advance = Phase::new(step);
    measure("direct additive", || {
        phase.advance(advance);
        spectrum.direct(phase, &gains, &motion)
    });
    measure("lookup additive", || {
        phase.advance(advance);
        spectrum.lookup(sine, phase, &gains, &motion).into()
    });
    measure("compiled static", || {
        phase.advance(advance);
        bank.sample(phase, step).into()
    });
}
