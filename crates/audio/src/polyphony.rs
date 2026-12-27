use aetherwave_conductor::SplitMix64;
use aetherwave_harmony::registry::LANE_COUNT;

const COUNT_SEED: u64 = 0x6A09_E667_F3BC_C909;
const DEGREE_SEED: u64 = 0xBB67_AE85_84CA_A73B;

const ESSENTIAL_MASK: u8 = 0b001_0101;
const OPTIONAL_DEGREES: [usize; 4] = [1, 3, 5, 6];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Polyphony {
    active_mask: u8,
}

impl Polyphony {
    fn voice_count(rng: &mut SplitMix64) -> usize {
        let roll = rng.next_f64();

        if roll < 0.20 {
            4
        } else if roll < 0.55 {
            5
        } else if roll < 0.85 {
            6
        } else {
            7
        }
    }

    pub fn seeded(seed: u64) -> Self {
        let mut count_rng = SplitMix64::new(seed ^ COUNT_SEED);
        let mut degree_rng = SplitMix64::new(seed ^ DEGREE_SEED);

        let count = Self::voice_count(&mut count_rng);
        let mut active_mask = ESSENTIAL_MASK;
        let mut optional = OPTIONAL_DEGREES;

        let required = count - ESSENTIAL_MASK.count_ones() as usize;

        for i in 0..required {
            let remaining = optional.len() - i;
            let selected = i + (degree_rng.next_f64() * remaining as f64) as usize;

            optional.swap(i, selected);

            active_mask |= 1 << optional[i];
        }

        Self { active_mask }
    }

    pub const fn mask(self) -> u8 {
        self.active_mask
    }

    pub const fn count(self) -> usize {
        self.active_mask.count_ones() as usize
    }

    pub const fn is_active(self, degree: usize) -> bool {
        degree < LANE_COUNT && self.active_mask & (1 << degree) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_seeds_generate_identical_polyphony() {
        let a = Polyphony::seeded(42);
        let b = Polyphony::seeded(42);

        assert_eq!(a, b);
    }

    #[test]
    fn voice_count_remains_within_bounds() {
        for seed in 0..10_000 {
            let selection = Polyphony::seeded(seed);

            assert!((4..=7).contains(&selection.count()));
        }
    }

    #[test]
    fn essential_degrees_are_always_present() {
        for seed in 0..10_000 {
            let selection = Polyphony::seeded(seed);

            assert!(selection.is_active(0));
            assert!(selection.is_active(2));
            assert!(selection.is_active(4));
        }
    }

    #[test]
    fn invalid_degree_indices_are_inactive() {
        let selection = Polyphony::seeded(42);

        assert!(!selection.is_active(7));
        assert!(!selection.is_active(8));
        assert!(!selection.is_active(usize::MAX));
    }

    #[test]
    fn every_supported_voice_count_is_reachable() {
        let mut observed = [false; 8];

        for seed in 0..10_000 {
            let selection = Polyphony::seeded(seed);

            observed[selection.count()] = true;
        }

        assert!(observed[4..=7].iter().all(|&seen| seen));
    }

    #[test]
    fn weighted_distribution_matches_expected_probabilities() {
        const SAMPLES: u64 = 100_000;

        let mut counts = [0u64; 8];

        for seed in 0..SAMPLES {
            let selection = Polyphony::seeded(seed);

            counts[selection.count()] += 1;
        }

        let expected = [(4, 0.20), (5, 0.35), (6, 0.30), (7, 0.15)];

        for (voices, probability) in expected {
            let actual = counts[voices] as f64 / SAMPLES as f64;

            assert!(
                (actual - probability).abs() < 0.01,
                "Unexpected distribution for {voices} voices: {actual}"
            );
        }
    }
}
