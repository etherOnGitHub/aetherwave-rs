use crate::envelope::SpectralEnvelope;
use crate::profile::{AudioPartial, FractionalPartial, MAX_PARTIALS};
use aetherwave_conductor::{RandomStreams, SplitMix64};

const MIN_HARMONICS: usize = 4;
const MAX_FRACTIONAL: usize = 64;
const HARMONIC_SEED: u64 = 0x4841_524D_4F4E_4943;
const SPACING_SEED: u64 = 0x5350_4143_494E_4700;
const FRACTIONAL_SEED: u64 = 0x4652_4143_5449_4F4E;
const FRACTIONAL_START: usize = 2;
const FRACTIONAL_MARGIN: f64 = 0.15;
// Separate motion streams keep the existing dimensions and weights reproducible.
const HARMONIC_MOTION: u64 = 0x4841_524D_4D4F_544E;
const FRACTIONAL_MOTION: u64 = 0x4652_4143_4D4F_544E;
const ENVELOPE_SEED: u64 = 0x454E_5645_4C4F_5045;
const WEIGHT_SEED: u64 = 0x5745_4947_4854_5300;
const FRACTIONAL_WEIGHT_SEED: u64 = 0x4652_4143_5747_4854;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicDistribution {
    Full,
    Odd,
    Even,
    Sparse,
}

impl HarmonicDistribution {
    pub fn seeded(seed: u64) -> Self {
        let mut rng = SplitMix64::new(seed ^ HARMONIC_SEED);

        let roll = rng.next_f64();

        if roll < 0.40 {
            Self::Full
        } else if roll < 0.65 {
            Self::Odd
        } else if roll < 0.85 {
            Self::Even
        } else {
            Self::Sparse
        }
    }

    fn next_harmonic(self, current: u16, rng: &mut SplitMix64) -> u16 {
        match self {
            Self::Full => current + 1,

            Self::Odd => current + 2,

            Self::Even => {
                if current == 1 {
                    2
                } else {
                    current + 2
                }
            }

            Self::Sparse => {
                let gap = 1 + (rng.next_f64() * 3.0) as u16;

                current + gap
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstrumentDimensions {
    harmonics: usize,
    fractional: usize,
}

impl InstrumentDimensions {
    pub fn seeded(seed: u64) -> Self {
        let mut rng = RandomStreams::new(seed).timbre;
        let density = rng.next_f64().min(rng.next_f64());
        let range = MAX_PARTIALS - MIN_HARMONICS + 1;
        let total = MIN_HARMONICS + (density * range as f64) as usize;
        let fractional_limit = (total - MIN_HARMONICS).min(MAX_FRACTIONAL);
        let fractional = (rng.next_f64() * (fractional_limit + 1) as f64) as usize;
        let harmonics = total - fractional;

        Self {
            harmonics,
            fractional,
        }
    }

    pub const fn harmonics(self) -> usize {
        self.harmonics
    }

    pub const fn fractional(self) -> usize {
        self.fractional
    }

    pub const fn total(self) -> usize {
        self.harmonics + self.fractional
    }

    pub fn generate_harmonics(self, seed: u64) -> Box<[AudioPartial]> {
        let distribution = HarmonicDistribution::seeded(seed);

        let mut rng = SplitMix64::new(seed ^ SPACING_SEED);

        let mut harmonic = 1_u16;

        let mut partials = Vec::with_capacity(self.harmonics);

        for _ in 0..self.harmonics {
            partials.push(AudioPartial::new(harmonic, 1.0, 0.0, 0.0));

            harmonic = distribution.next_harmonic(harmonic, &mut rng);
        }

        partials.into_boxed_slice()
    }

    pub fn generate_fractional(self, seed: u64) -> Box<[FractionalPartial]> {
        let mut rng = SplitMix64::new(seed ^ FRACTIONAL_SEED);
        let width = 1.0 - 2.0 * FRACTIONAL_MARGIN;
        let mut partials = Vec::with_capacity(self.fractional);

        for index in 0..self.fractional {
            let base = (index + FRACTIONAL_START) as f64;
            let offset = FRACTIONAL_MARGIN + rng.next_f64() * width;
            let ratio = base + offset;

            partials.push(FractionalPartial::new(ratio, 1.0, 0.0, 0.0));
        }

        partials.into_boxed_slice()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedInstrument {
    harmonics: Box<[AudioPartial]>,
    fractional: Box<[FractionalPartial]>,
    envelope: SpectralEnvelope,
    fractional_strength: f32,
}

impl GeneratedInstrument {
    pub fn seeded(seed: u64) -> Self {
        let dimensions = InstrumentDimensions::seeded(seed);
        let mut harmonics = dimensions.generate_harmonics(seed);
        let mut fractional = dimensions.generate_fractional(seed);
        let mut envelope_rng = SplitMix64::new(seed ^ ENVELOPE_SEED);
        let mut harmonic_rng = SplitMix64::new(seed ^ WEIGHT_SEED);
        let mut fractional_rng = SplitMix64::new(seed ^ FRACTIONAL_WEIGHT_SEED);
        let rolloff = 0.25 + envelope_rng.next_f64() * 2.25;
        let envelope = SpectralEnvelope::new(rolloff).expect("Generated rolloff must be valid");
        let fractional_strength = 0.05 + envelope_rng.next_f32() * 0.35;

        // Drift is in radians per second. Keep the pitch anchor stationary.
        let mut motion = SplitMix64::new(seed ^ HARMONIC_MOTION);
        for partial in &mut harmonics {
            partial.phase = motion.next_f32();
            if partial.harmonic != 1 {
                partial.drift = (motion.next_f64() - 0.5) * 0.36;
            }
            let weight = if partial.harmonic == 1 {
                1.0
            } else {
                0.60 + harmonic_rng.next_f32() * 0.40
            };

            partial.amplitude = envelope.apply(f64::from(partial.harmonic), weight);
        }

        let mut motion = SplitMix64::new(seed ^ FRACTIONAL_MOTION);
        for partial in &mut fractional {
            partial.phase = motion.next_f32();
            partial.drift = (motion.next_f64() - 0.5) * 0.36;
            let weight = 0.60 + fractional_rng.next_f32() * 0.40;

            partial.amplitude = envelope.apply(partial.ratio, weight * fractional_strength);
        }

        Self {
            harmonics,
            fractional,
            envelope,
            fractional_strength,
        }
    }

    // Scale both banks together once, preserving their relative balance.
    // For independent sinusoids mean square is half the sum of squared amplitudes.
    pub(crate) fn into_playback(mut self) -> (Box<[AudioPartial]>, Box<[FractionalPartial]>) {
        use crate::profile::{ACTIVE_PARTIALS, FRACTIONAL_PARTIALS};
        let reference = energy(&ACTIVE_PARTIALS, &FRACTIONAL_PARTIALS);
        let gain = (reference / energy(&self.harmonics, &self.fractional)).sqrt() as f32;
        for p in &mut self.harmonics {
            p.amplitude *= gain;
        }
        for p in &mut self.fractional {
            p.amplitude *= gain;
        }
        (self.harmonics, self.fractional)
    }

    pub fn harmonics(&self) -> &[AudioPartial] {
        &self.harmonics
    }

    pub fn fractional(&self) -> &[FractionalPartial] {
        &self.fractional
    }

    pub const fn envelope(&self) -> SpectralEnvelope {
        self.envelope
    }

    pub const fn fractional_strength(&self) -> f32 {
        self.fractional_strength
    }
}

fn energy(harmonics: &[AudioPartial], fractional: &[FractionalPartial]) -> f64 {
    harmonics
        .iter()
        .map(|p| p.amplitude)
        .chain(fractional.iter().map(|p| p.amplitude))
        .map(|x| f64::from(x).powi(2))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_matches_reference_energy_across_densities() {
        use crate::profile::{ACTIVE_PARTIALS, FRACTIONAL_PARTIALS};
        let reference = energy(&ACTIVE_PARTIALS, &FRACTIONAL_PARTIALS);
        for seed in 0..10_000 {
            let (h, f) = GeneratedInstrument::seeded(seed).into_playback();
            assert!((energy(&h, &f) - reference).abs() < 1e-8);
            assert_eq!(h[0].drift, 0.);
            assert!(h.iter().skip(1).all(|p| p.amplitude < h[0].amplitude));
            for (phase, drift) in h
                .iter()
                .map(|p| (p.phase, p.drift))
                .chain(f.iter().map(|p| (p.phase, p.drift)))
            {
                assert!((0.0..1.0).contains(&phase));
                assert!(drift.abs() <= 0.18);
            }
        }
    }

    #[test]
    fn identical_seeds_generate_identical_dimensions() {
        for seed in 0..10_000 {
            assert_eq!(
                InstrumentDimensions::seeded(seed),
                InstrumentDimensions::seeded(seed)
            );
        }
    }

    #[test]
    fn generated_dimensions_respect_partial_budget() {
        for seed in 0..100_000 {
            let dimensions = InstrumentDimensions::seeded(seed);

            assert!(dimensions.harmonics() >= MIN_HARMONICS);
            assert!(dimensions.fractional() <= MAX_FRACTIONAL);
            assert!(dimensions.total() <= MAX_PARTIALS);
        }
    }

    #[test]
    fn known_seed_preserves_dimensions() {
        let dimensions = InstrumentDimensions::seeded(42);

        assert_eq!(dimensions.harmonics(), 31);
        assert_eq!(dimensions.fractional(), 32);
        assert_eq!(dimensions.total(), 63);
    }

    #[test]
    fn generated_harmonics_match_dimensions() {
        for seed in 0..10_000 {
            let dimensions = InstrumentDimensions::seeded(seed);

            let partials = dimensions.generate_harmonics(seed);

            assert_eq!(partials.len(), dimensions.harmonics());
        }
    }

    #[test]
    fn fundamental_is_always_present() {
        for seed in 0..10_000 {
            let dimensions = InstrumentDimensions::seeded(seed);

            let partials = dimensions.generate_harmonics(seed);

            assert_eq!(partials[0].harmonic, 1);
        }
    }

    #[test]
    fn harmonics_are_strictly_ascending() {
        for seed in 0..10_000 {
            let dimensions = InstrumentDimensions::seeded(seed);

            let partials = dimensions.generate_harmonics(seed);

            assert!(
                partials
                    .windows(2)
                    .all(|pair| { pair[0].harmonic < pair[1].harmonic })
            );
        }
    }

    #[test]
    fn identical_seeds_generate_identical_harmonics() {
        for seed in 0..10_000 {
            let dimensions = InstrumentDimensions::seeded(seed);

            let a = dimensions.generate_harmonics(seed);
            let b = dimensions.generate_harmonics(seed);

            assert_eq!(a, b);
        }
    }

    #[test]
    fn generated_fractional_matches_dimensions() {
        for seed in 0..10_000 {
            let dimensions = InstrumentDimensions::seeded(seed);

            let partials = dimensions.generate_fractional(seed);

            assert_eq!(partials.len(), dimensions.fractional());
        }
    }

    #[test]
    fn fractional_ratios_are_valid() {
        for seed in 0..10_000 {
            let dimensions = InstrumentDimensions::seeded(seed);

            let partials = dimensions.generate_fractional(seed);

            for partial in &partials {
                assert!(partial.ratio.is_finite());
                assert!(partial.ratio > 2.0);

                let distance = (partial.ratio - partial.ratio.round()).abs();

                assert!(distance >= FRACTIONAL_MARGIN - 1e-12);
            }
        }
    }

    #[test]
    fn fractional_ratios_are_strictly_ascending() {
        for seed in 0..10_000 {
            let dimensions = InstrumentDimensions::seeded(seed);

            let partials = dimensions.generate_fractional(seed);

            assert!(
                partials
                    .windows(2)
                    .all(|pair| pair[0].ratio < pair[1].ratio)
            );
        }
    }

    #[test]
    fn identical_seeds_generate_identical_fractional_partials() {
        for seed in 0..10_000 {
            let dimensions = InstrumentDimensions::seeded(seed);

            let a = dimensions.generate_fractional(seed);
            let b = dimensions.generate_fractional(seed);

            assert_eq!(a, b);
        }
    }

    #[test]
    fn zero_fractional_count_produces_empty_bank() {
        let dimensions = InstrumentDimensions {
            harmonics: 8,
            fractional: 0,
        };

        assert!(dimensions.generate_fractional(42).is_empty());
    }

    #[test]
    fn generated_instruments_are_deterministic() {
        for seed in 0..1_000 {
            let a = GeneratedInstrument::seeded(seed);
            let b = GeneratedInstrument::seeded(seed);

            assert_eq!(a, b);
        }
    }

    #[test]
    fn generated_envelopes_respect_boundaries() {
        for seed in 0..10_000 {
            let instrument = GeneratedInstrument::seeded(seed);

            let rolloff = instrument.envelope().rolloff();

            assert!((0.25..=2.5).contains(&rolloff));

            assert!((0.05..=0.40).contains(&instrument.fractional_strength()));
        }
    }

    #[test]
    fn fundamental_retains_full_relative_amplitude() {
        for seed in 0..10_000 {
            let instrument = GeneratedInstrument::seeded(seed);

            let fundamental = instrument.harmonics()[0];

            assert_eq!(fundamental.harmonic, 1);
            assert_eq!(fundamental.amplitude, 1.0);
        }
    }

    #[test]
    fn generated_amplitudes_are_valid() {
        for seed in 0..10_000 {
            let instrument = GeneratedInstrument::seeded(seed);

            for partial in instrument.harmonics() {
                assert!(partial.amplitude.is_finite());
                assert!(partial.amplitude > 0.0);
                assert!(partial.amplitude <= 1.0);
            }

            for partial in instrument.fractional() {
                assert!(partial.amplitude.is_finite());
                assert!(partial.amplitude > 0.0);

                assert!(partial.amplitude <= instrument.fractional_strength());
            }
        }
    }
}
