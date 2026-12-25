//! Release profiling only. Times include the render call and black-box barriers.
use aetherwave_audio::{AudioProcessor, SpectralVoice, UnisonVoice, drone::Drone};
use aetherwave_waves::SpectralRibbon;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    hint::black_box,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};
static COUNT: AtomicUsize = AtomicUsize::new(0);
struct Counter;
// SAFETY: this single-purpose executable forwards every pointer and layout
// to System unchanged. The atomic increment neither allocates nor unwinds.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        COUNT.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Counter = Counter;
fn run(name: &str, mut f: impl FnMut(usize)) {
    for i in 0..500 {
        f(i)
    }
    let mut times = Vec::with_capacity(3000);
    let before = COUNT.load(Relaxed);
    for i in 0..3000 {
        let t = Instant::now();
        f(i);
        times.push(t.elapsed().as_nanos() as u64);
    }
    let n = COUNT.load(Relaxed) - before;
    assert_eq!(n, 0, "{name} allocated during rendering");
    times.sort_unstable();
    println!(
        "{name} {} {} {} {} {} {n}",
        times.iter().sum::<u64>() / 3000,
        times[1499],
        times[2849],
        times[2969],
        times[2999]
    );
}
fn main() {
    println!(
        "bytes AudioProcessor {} Drone {} SpectralVoice {}",
        size_of::<AudioProcessor>(),
        size_of::<Drone>(),
        size_of::<SpectralVoice>()
    );
    println!("case mean_ns median_ns p95_ns p99_ns max_ns allocations");
    let before = COUNT.load(Relaxed);
    let probe = black_box(Box::new(0u64));
    assert!(COUNT.load(Relaxed) > before, "allocation counter inactive");
    drop(probe);
    let p = AudioProcessor::new(48000.);
    let mut d = Drone::new(p.harmony(), 48000.);
    let mut u = UnisonVoice::from_frequency(220., 48000.);
    let mut v = SpectralVoice::new(57, 48000.);
    let r = black_box(SpectralRibbon::default());
    let o = r.master_primary;
    macro_rules! block {
        ($name:expr,$time:ident,$expr:expr) => {{
            let mut k = 0u32;
            run($name, |_| {
                for _ in 0..128 {
                    let $time = k as f32 / 48000.;
                    black_box($expr);
                    k += 1;
                }
            });
        }};
    }
    block!("partial", t, o.periodic_sample((t * 220.).fract(), t, 3));
    block!("ribbon", t, r.audio_sample((t * 220.).fract(), t));
    block!("voice", t, v.next_sample(t));
    block!("unison", t, u.next_sample(t));
    block!("drone", _t, d.render(p.harmony()));
    for (rate, b) in [
        (48000, 128),
        (44100, 128),
        (96000, 128),
        (48000, 64),
        (48000, 256),
        (48000, 512),
    ] {
        for kind in ["stationary", "glide", "interrupt"] {
            let mut p = AudioProcessor::new(rate as f32);
            p.set_gain(0.1);
            if kind == "glide" {
                p.next_fifth(60.).unwrap();
            }
            run(&format!("{rate}/{b}/{kind}"), |i| {
                if kind == "interrupt" {
                    if i % 2 == 0 {
                        p.next_fifth(1.).unwrap()
                    } else {
                        p.previous_fifth(1.).unwrap()
                    }
                }
                assert!(black_box(&mut p).process(b));
                black_box(&p);
            });
        }
    }
    for n in [2, 4] {
        let mut ps: Vec<_> = (0..n).map(|_| AudioProcessor::new(48000.)).collect();
        for p in &mut ps {
            p.set_gain(0.1);
        }
        run(&format!("x{n}"), |_| {
            for p in &mut ps {
                assert!(black_box(&mut *p).process(128));
                black_box(&*p);
            }
        });
    }
}
