#[derive(Debug, Clone, Copy)]
pub struct RegisterPolicy {
    thresholds: [(f64, u8); 5],
    minimum: u8,
}

impl RegisterPolicy {
    pub const DRONE: Self = Self {
        thresholds: [(65.0, 12), (100.0, 7), (150.0, 5), (220.0, 3), (330.0, 2)],
        minimum: 1,
    };

    pub fn minimum_interval(&self, lower_hz: f64) -> u8 {
        for &(threshold, interval) in &self.thresholds {
            if lower_hz < threshold {
                return interval;
            }
        }

        self.minimum
    }

    pub fn conflicts(&self, a_hz: f64, b_hz: f64) -> bool {
        if !a_hz.is_finite() || !b_hz.is_finite() || a_hz <= 0.0 || b_hz <= 0.0 {
            return true;
        }

        let lower = a_hz.min(b_hz);
        let upper = a_hz.max(b_hz);

        let minimum = self.minimum_interval(lower);

        let ratio = (f64::from(minimum) / 12.0).exp2();

        upper < lower * ratio * (1.0 - 1e-12)
    }

    pub fn transition_penalty(
        &self,
        start_a: f64,
        target_a: f64,
        start_b: f64,
        target_b: f64,
    ) -> u16 {
        const INTERVALS: usize = 16;
        const BASS_LIMIT_HZ: f64 = 150.0;

        if [start_a, target_a, start_b, target_b]
            .iter()
            .any(|hz| !hz.is_finite() || *hz <= 0.0)
        {
            return u16::MAX;
        }

        let step_a = (target_a / start_a).powf(1.0 / INTERVALS as f64);
        let step_b = (target_b / start_b).powf(1.0 / INTERVALS as f64);

        let mut a = start_a;
        let mut b = start_b;

        let mut penalty = 0u16;

        for _ in 1..INTERVALS {
            a *= step_a;
            b *= step_b;

            if a < BASS_LIMIT_HZ && b < BASS_LIMIT_HZ && self.conflicts(a, b) {
                penalty += 1;
            }
        }
        penalty
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{note::Note, pitch::PitchClass};

    #[test]
    fn lower_register_requires_wider_spacing() {
        let policy = RegisterPolicy::DRONE;

        assert_eq!(policy.minimum_interval(40.0), 12);
        assert_eq!(policy.minimum_interval(80.0), 7);
        assert_eq!(policy.minimum_interval(120.0), 5);
        assert_eq!(policy.minimum_interval(180.0), 3);
        assert_eq!(policy.minimum_interval(260.0), 2);
        assert_eq!(policy.minimum_interval(440.0), 1);
    }

    #[test]
    fn low_major_second_conflicts() {
        let policy = RegisterPolicy::DRONE;

        let c2 = Note::new(PitchClass::C, 2).unwrap();
        let d2 = Note::new(PitchClass::D, 2).unwrap();

        assert!(policy.conflicts(c2.frequency(), d2.frequency()));
    }

    #[test]
    fn low_perfect_fifth_is_permitted() {
        let policy = RegisterPolicy::DRONE;

        let c2 = Note::new(PitchClass::C, 2).unwrap();
        let g2 = Note::new(PitchClass::G, 2).unwrap();

        assert!(!policy.conflicts(c2.frequency(), g2.frequency()));
    }

    #[test]
    fn high_minor_second_is_permitted() {
        let policy = RegisterPolicy::DRONE;

        let a4 = Note::new(PitchClass::A, 4).unwrap();
        let as4 = Note::new(PitchClass::As, 4).unwrap();

        assert!(!policy.conflicts(a4.frequency(), as4.frequency()));
    }

    #[test]
    fn collision_detection_is_symmetric() {
        let policy = RegisterPolicy::DRONE;

        assert_eq!(policy.conflicts(80.0, 90.0), policy.conflicts(90.0, 80.0),);
    }

    #[test]
    fn octave_displacement_resolves_collision() {
        let policy = RegisterPolicy::DRONE;

        let c2 = Note::new(PitchClass::C, 2).unwrap();
        let d2 = Note::new(PitchClass::D, 2).unwrap();
        let d3 = d2.transpose_octaves(1).unwrap();

        assert!(policy.conflicts(c2.frequency(), d2.frequency()));
        assert!(!policy.conflicts(c2.frequency(), d3.frequency()));
    }

    #[test]
    fn invalid_frequencies_are_rejected() {
        let policy = RegisterPolicy::DRONE;

        assert!(policy.conflicts(0.0, 440.0));
        assert!(policy.conflicts(-1.0, 440.0));
        assert!(policy.conflicts(f64::NAN, 440.0));
        assert!(policy.conflicts(440.0, f64::INFINITY));
    }

    #[test]
    fn separated_bass_trajectories_have_no_penalty() {
        let policy = RegisterPolicy::DRONE;

        let penalty = policy.transition_penalty(50.0, 60.0, 120.0, 140.0);

        assert_eq!(penalty, 0);
    }

    #[test]
    fn crossing_bass_trajectories_are_penalised() {
        let policy = RegisterPolicy::DRONE;

        let penalty = policy.transition_penalty(65.0, 130.0, 130.0, 65.0);

        assert!(penalty > 0);
    }

    #[test]
    fn persistent_bass_collision_receives_maximum_sample_penalty() {
        let policy = RegisterPolicy::DRONE;

        let penalty = policy.transition_penalty(65.0, 65.0, 70.0, 70.0);

        assert_eq!(penalty, 15);
    }

    #[test]
    fn upper_register_crossings_are_permitted() {
        let policy = RegisterPolicy::DRONE;

        let penalty = policy.transition_penalty(440.0, 880.0, 880.0, 440.0);

        assert_eq!(penalty, 0);
    }

    #[test]
    fn transition_penalty_is_symmetric() {
        let policy = RegisterPolicy::DRONE;

        let first = policy.transition_penalty(65.0, 130.0, 110.0, 85.0);

        let second = policy.transition_penalty(110.0, 85.0, 65.0, 130.0);

        assert_eq!(first, second);
    }

    #[test]
    fn invalid_transition_endpoints_are_rejected() {
        let policy = RegisterPolicy::DRONE;

        assert_eq!(
            policy.transition_penalty(f64::NAN, 130.0, 110.0, 85.0,),
            u16::MAX,
        );
    }
}
