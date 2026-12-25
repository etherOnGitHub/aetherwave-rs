pub const MIN_FREQUENCY_HZ: f64 = 1.0;
pub const MAX_FREQUENCY_HZ: f64 = 20_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrajectoryError {
    InvalidFrequency,
}

#[derive(Debug, Clone, Copy)]
pub struct PitchTrajectory {
    current_hz: f64,
    target_hz: f64,
    multiplier: f64,
    remaining: u32,
}

impl PitchTrajectory {
    pub fn new(frequency: f64) -> Result<Self, TrajectoryError> {
        Self::validate_frequency(frequency)?;

        Ok(Self {
            current_hz: frequency,
            target_hz: frequency,
            multiplier: 1.0,
            remaining: 0,
        })
    }

    fn validate_frequency(frequency: f64) -> Result<(), TrajectoryError> {
        if (MIN_FREQUENCY_HZ..=MAX_FREQUENCY_HZ).contains(&frequency) {
            Ok(())
        } else {
            Err(TrajectoryError::InvalidFrequency)
        }
    }

    pub fn retarget(&mut self, target_hz: f64, samples: u32) -> Result<(), TrajectoryError> {
        Self::validate_frequency(target_hz)?;

        if samples == 0 || target_hz == self.current_hz {
            self.snap_to(target_hz);
            return Ok(());
        }

        let log_distance = target_hz.ln() - self.current_hz.ln();

        let multiplier = (log_distance / f64::from(samples)).exp();

        self.target_hz = target_hz;
        self.multiplier = multiplier;
        self.remaining = samples;

        Ok(())
    }

    #[inline]
    pub const fn current_hz(&self) -> f64 {
        self.current_hz
    }

    #[inline]
    pub const fn remaining(&self) -> u32 {
        self.remaining
    }

    #[inline]
    pub const fn target_hz(&self) -> f64 {
        self.target_hz
    }

    #[inline]
    pub const fn is_active(&self) -> bool {
        self.remaining != 0
    }

    #[inline]
    fn snap_to(&mut self, frequency: f64) {
        self.current_hz = frequency;
        self.target_hz = frequency;
        self.multiplier = 1.0;
        self.remaining = 0;
    }

    #[inline]
    pub fn advance(&mut self) -> f64 {
        if self.remaining == 0 {
            return self.current_hz;
        }

        self.remaining -= 1;

        if self.remaining == 0 {
            self.snap_to(self.target_hz);
        } else {
            self.current_hz *= self.multiplier;
        }

        self.current_hz
    }

    pub fn retarget_cents(&mut self, cents: i16, samples: u32) -> Result<(), TrajectoryError> {
        let ratio = 2.0_f64.powf(f64::from(cents) / 1200.0);

        let target = self.target_hz * ratio;

        self.retarget(target, samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1e-9;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < EPSILON,
            "Expected {expected}, received {actual}"
        );
    }

    #[test]
    fn stationary_frequency_remains_constant() {
        let mut trajectory = PitchTrajectory::new(440.0).unwrap();

        for _ in 0..48_000 {
            assert_eq!(trajectory.advance(), 440.0);
        }

        assert!(!trajectory.is_active());
    }

    #[test]
    fn octave_midpoint_is_musically_correct() {
        let mut trajectory = PitchTrajectory::new(220.0).unwrap();

        trajectory.retarget(440.0, 100).unwrap();

        for _ in 0..50 {
            trajectory.advance();
        }

        // Half an octave is 600 cents.
        assert_close(trajectory.current_hz(), 220.0 * 2.0_f64.sqrt());
    }

    #[test]
    fn reaches_exact_target_after_requested_samples() {
        let mut trajectory = PitchTrajectory::new(220.0).unwrap();

        trajectory.retarget(440.0, 48_000).unwrap();

        for _ in 0..47_999 {
            trajectory.advance();
        }

        assert!(trajectory.is_active());
        assert_eq!(trajectory.remaining(), 1);

        assert_eq!(trajectory.advance(), 440.0);
        assert!(!trajectory.is_active());
    }

    #[test]
    fn downward_transition_is_monotonic() {
        let mut trajectory = PitchTrajectory::new(440.0).unwrap();

        trajectory.retarget(220.0, 100).unwrap();

        let mut previous = trajectory.current_hz();

        while trajectory.is_active() {
            let current = trajectory.advance();

            assert!(current <= previous);

            previous = current;
        }

        assert_eq!(trajectory.current_hz(), 220.0);
    }

    #[test]
    fn interrupted_transition_preserves_frequency() {
        let mut trajectory = PitchTrajectory::new(220.0).unwrap();

        trajectory.retarget(440.0, 100).unwrap();

        for _ in 0..40 {
            trajectory.advance();
        }

        let before = trajectory.current_hz();

        trajectory.retarget(330.0, 100).unwrap();

        // Retargeting must not cause a frequency jump.
        assert_eq!(trajectory.current_hz(), before);

        for _ in 0..100 {
            trajectory.advance();
        }

        assert_eq!(trajectory.current_hz(), 330.0);
    }

    #[test]
    fn relative_retarget_preserves_destination() {
        let mut trajectory = PitchTrajectory::new(220.0).unwrap();

        trajectory.retarget_cents(1200, 100).unwrap();

        for _ in 0..50 {
            trajectory.advance();
        }

        // Add another octave to the previous destination.
        trajectory.retarget_cents(1200, 100).unwrap();

        assert_close(trajectory.target_hz(), 880.0);

        for _ in 0..100 {
            trajectory.advance();
        }

        assert_close(trajectory.current_hz(), 880.0);
    }

    #[test]
    fn zero_duration_snaps_immediately() {
        let mut trajectory = PitchTrajectory::new(220.0).unwrap();

        trajectory.retarget(440.0, 0).unwrap();

        assert_eq!(trajectory.current_hz(), 440.0);
        assert!(!trajectory.is_active());
    }

    #[test]
    fn invalid_frequencies_are_rejected() {
        for invalid in [0.0, -440.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(PitchTrajectory::new(invalid).is_err());

            let mut trajectory = PitchTrajectory::new(440.0).unwrap();

            assert!(trajectory.retarget(invalid, 100).is_err());

            // Failed requests must not mutate state.
            assert_eq!(trajectory.current_hz(), 440.0);
            assert!(!trajectory.is_active());
        }
    }

    #[test]
    fn long_transition_reaches_exact_destination() {
        let mut trajectory = PitchTrajectory::new(220.0).unwrap();

        // One minute at 48 kHz.
        let samples = 48_000 * 60;

        trajectory.retarget(440.0, samples).unwrap();

        for _ in 0..samples {
            trajectory.advance();
        }

        assert_eq!(trajectory.current_hz(), 440.0);
        assert!(!trajectory.is_active());
    }
    #[test]
    fn frequency_boundaries_are_enforced() {
        assert!(PitchTrajectory::new(MIN_FREQUENCY_HZ).is_ok());

        assert!(PitchTrajectory::new(MAX_FREQUENCY_HZ).is_ok());

        assert!(PitchTrajectory::new(MIN_FREQUENCY_HZ / 2.0).is_err());

        assert!(PitchTrajectory::new(MAX_FREQUENCY_HZ * 2.0).is_err());
    }
}
