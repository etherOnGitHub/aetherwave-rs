use aetherwave_waves::{PARTIAL_COUNT, SOUND_BANK, SpectralProfile, SpectralRibbon};
use std::f64::consts::TAU;

#[test]
fn bank_preserves_preset_order_and_distinct_profiles() {
    // Keep existing indices stable when adding new sounds.
    assert_eq!(
        SOUND_BANK[..3],
        [
            SpectralProfile::RIBBON,
            SpectralProfile::VELVET,
            SpectralProfile::GLASS,
        ]
    );
    for (i, profile) in SOUND_BANK.iter().enumerate() {
        assert!(!SOUND_BANK[..i].contains(profile), "duplicate preset {i}");
    }
}

#[test]
fn bank_has_valid_partials_and_consistent_peak_bounds() {
    for (i, profile) in SOUND_BANK.iter().enumerate() {
        let mut bound = 0.0;
        for (j, p) in profile.partials.iter().enumerate() {
            assert!(p.harmonic > 0 && p.amplitude.is_finite() && p.amplitude > 0.0);
            assert!(p.drift.is_finite() && p.phase.is_finite());
            let previous = &profile.partials[..j];
            assert!(!previous.iter().any(|q| q.harmonic == p.harmonic));
            bound += p.amplitude;
        }
        // Sum of magnitudes bounds a single voice, independent of phase.
        assert!((bound - 0.335).abs() < 1e-6, "preset {i}: {bound}");
    }
}

#[test]
fn ribbon_preserves_the_original_partial_order_and_drift() {
    // Pin the original audio constants independently of the new profile.
    let expected = [
        (3, 0.0525, 0.4),
        (1, 0.0225, -0.15),
        (6, 0.195, 0.125),
        (10, 0.065, -0.0875),
    ];
    assert_eq!(PARTIAL_COUNT, expected.len());
    for (p, coefficients) in SpectralProfile::RIBBON.partials.iter().zip(expected) {
        assert_eq!((p.harmonic, p.amplitude, p.drift), coefficients);
        assert_eq!(p.phase, 0.0);
    }
}

#[test]
fn ribbon_matches_the_original_wave_at_multiple_phases_and_times() {
    let reference = SpectralRibbon::default();
    for seconds in [0.0_f32, 0.25, 1.0, 4.0, 12.0] {
        for index in 0..1024 {
            let phase = index as f32 / 1024.0;
            // Phase offsets are in cycles, while drift is in radians per second.
            let sample: f64 = SpectralProfile::RIBBON
                .partials
                .iter()
                .map(|p| {
                    let cycles = f64::from(phase) * f64::from(p.harmonic) + f64::from(p.phase);
                    f64::from(p.amplitude) * (TAU * cycles + p.drift * f64::from(seconds)).sin()
                })
                .sum();
            let original = f64::from(reference.audio_sample(phase, seconds));
            assert!(
                (sample - original).abs() < 2e-6,
                "phase={phase}, seconds={seconds}"
            );
        }
    }
}
