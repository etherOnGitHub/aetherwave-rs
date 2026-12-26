use aetherwave_conductor::{RandomStreams, SplitMix64};
use std::mem::size_of;

#[test]
fn matches_splitmix64_reference_sequence() {
    // Pin replay behaviour independently of the implementation.
    let mut rng = SplitMix64::new(0);
    for expected in [
        0xe220_a839_7b1d_cdaf,
        0x6e78_9e6a_a1b9_65f4,
        0x06c4_5d18_8009_454f,
        0xf88b_b8a8_724c_81ec,
    ] {
        assert_eq!(rng.next_u64(), expected);
    }
}

#[test]
fn repeated_seeds_replay_including_wrapping_boundaries() {
    for seed in [0, 42, u64::MAX] {
        let mut a = SplitMix64::new(seed);
        let mut b = SplitMix64::new(seed);
        for _ in 0..1024 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }
    assert_eq!(SplitMix64::new(u64::MAX).next_u64(), 0xe4d9_7177_1b65_2c20);
}

#[test]
fn different_seeds_produce_different_sequences() {
    let sequence = |seed| {
        let mut rng = SplitMix64::new(seed);
        std::array::from_fn::<_, 16, _>(|_| rng.next_u64())
    };
    assert_ne!(sequence(42), sequence(43));
}

#[test]
fn normalized_floats_stay_below_one() {
    let mut rng = SplitMix64::new(12345);
    for _ in 0..100_000 {
        assert!((0.0..1.0).contains(&rng.next_f32()));
        assert!((0.0..1.0).contains(&rng.next_f64()));
    }
}

#[test]
fn probability_endpoints_each_consume_one_draw() {
    let mut rng = SplitMix64::new(1);
    let mut control = rng.clone();
    assert!(!rng.chance(0.0));
    assert!(rng.chance(1.0));
    control.next_u64();
    control.next_u64();
    assert_eq!(rng.next_u64(), control.next_u64());
}

#[test]
fn rejected_inputs_preserve_replay_position() {
    let mut rng = SplitMix64::new(42);
    let mut control = rng.clone();
    for p in [-0.01, 1.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!rng.chance(p));
    }
    for (lo, hi) in [
        (2.0, 1.0),
        (f64::NAN, 1.0),
        (0.0, f64::INFINITY),
        (-f64::MAX, f64::MAX),
    ] {
        assert_eq!(rng.range_f64(lo, hi), None);
    }
    assert_eq!(rng.next_u64(), control.next_u64());
}

#[test]
fn ranges_support_fixed_durations_and_signed_modulation() {
    let mut rng = SplitMix64::new(19);
    assert_eq!(rng.range_f64(6.0, 6.0), Some(6.0));
    for _ in 0..4096 {
        for (lo, hi) in [(6.0, 20.0), (-1.0, 1.0), (-30.0, -5.0)] {
            assert!((lo..=hi).contains(&rng.range_f64(lo, hi).unwrap()));
        }
    }
}

#[test]
fn extra_timbre_draws_leave_other_streams_unchanged() {
    let mut a = RandomStreams::new(12345);
    let mut b = RandomStreams::new(12345);
    for _ in 0..1000 {
        a.timbre.next_f32();
    }
    for _ in 0..128 {
        assert_eq!(a.harmony.next_u64(), b.harmony.next_u64());
        assert_eq!(a.timing.next_u64(), b.timing.next_u64());
        assert_eq!(a.personality.next_u64(), b.personality.next_u64());
    }
    assert_ne!(a.timbre.next_u64(), b.timbre.next_u64());
}

#[test]
fn subsystem_draws_are_distinct_within_a_session() {
    let mut streams = RandomStreams::new(0);
    let mut draws = [
        streams.harmony.next_u64(),
        streams.timing.next_u64(),
        streams.timbre.next_u64(),
        streams.personality.next_u64(),
    ];
    draws.sort_unstable();
    assert!(draws.windows(2).all(|w| w[0] != w[1]));
}

#[test]
fn fixed_seed_distribution_smoke_test() {
    // Broad regression guard for scaling errors, not a statistical certification.
    let mut rng = SplitMix64::new(2026);
    let hits = (0..100_000).filter(|_| rng.chance(0.25)).count();
    assert!((24_000..=26_000).contains(&hits), "hits: {hits}");
}

#[test]
fn state_uses_one_word_per_stream() {
    assert_eq!(size_of::<SplitMix64>(), 8);
    assert_eq!(size_of::<RandomStreams>(), 32);
}
