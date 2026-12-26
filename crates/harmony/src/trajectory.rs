pub const MIN_FREQUENCY_HZ: f64 = 1.0;
pub const MAX_FREQUENCY_HZ: f64 = 20_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrajectoryError {
    InvalidFrequency,
}

#[derive(Debug, Clone, Copy)]
pub struct PitchTrajectory {
    origin_hz: f64,
    current_hz: f64,
    target_hz: f64,
    multiplier: f64,
    remaining: u32,
    total_samples: u32,
}

impl PitchTrajectory {
    pub fn new(frequency: f64) -> Result<Self, TrajectoryError> {
        Self::validate_frequency(frequency)?;

        Ok(Self {
            origin_hz: frequency,
            current_hz: frequency,
            target_hz: frequency,
            multiplier: 1.0,
            remaining: 0,
            total_samples: 0,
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

        self.origin_hz = self.current_hz;
        self.total_samples = samples;

        self.target_hz = target_hz;
        self.multiplier = multiplier;
        self.remaining = samples;

        Ok(())
    }

    #[inline]
    pub const fn origin_hz(&self) -> f64 {
        self.origin_hz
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
    pub const fn total_samples(&self) -> u32 {
        self.total_samples
    }

    #[inline]
    fn snap_to(&mut self, frequency: f64) {
        self.origin_hz = frequency;
        self.current_hz = frequency;
        self.target_hz = frequency;
        self.multiplier = 1.0;
        self.remaining = 0;
        self.total_samples = 0;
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

    #[inline]
    pub fn progress(&self) -> f64 {
        if self.total_samples == 0 {
            return 1.0;
        }

        let elapsed = self.total_samples - self.remaining;

        f64::from(elapsed) / f64::from(self.total_samples)
    }

    #[inline]
    pub fn cents_displacement(&self) -> f64 {
        if !self.is_active() {
            return 0.0;
        }

        1200.0 * (self.current_hz / self.origin_hz).log2()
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

    // Settled lanes report completion and clear the previous glide's metadata.
    fn assert_settled(t: &PitchTrajectory, hz: f64) {
        assert!(!t.is_active());
        assert_eq!(t.remaining(), 0);
        assert_eq!(t.total_samples(), 0);
        assert_close(t.origin_hz(), hz);
        assert_close(t.current_hz(), hz);
        assert_close(t.target_hz(), hz);
        assert_close(t.progress(), 1.0);
        assert_close(t.cents_displacement(), 0.0);
    }

    #[test]
    fn telemetry_tracks_signed_octaves_sample_by_sample() {
        for (target, cents) in [(880.0, 1200.0), (220.0, -1200.0)] {
            let mut t = PitchTrajectory::new(440.0).unwrap();
            assert_settled(&t, 440.0);
            t.retarget(target, 8).unwrap();

            // Each sample covers one eighth of an octave in either direction.
            for elapsed in 0..8 {
                let fraction = f64::from(elapsed) / 8.0;
                assert_eq!(t.total_samples(), 8);
                assert_eq!(t.remaining(), 8 - elapsed);
                assert_close(t.origin_hz(), 440.0);
                assert_close(t.progress(), fraction);
                assert_close(t.cents_displacement(), cents * fraction);
                t.advance();
            }
            assert_settled(&t, target);
        }
    }

    #[test]
    fn telemetry_restarts_at_the_interrupted_pitch() {
        let mut t = PitchTrajectory::new(440.0).unwrap();
        t.retarget(880.0, 8).unwrap();
        t.advance();
        t.advance();
        let interrupted = t.current_hz();
        assert_close(t.cents_displacement(), 300.0);

        // Reverse direction and change duration while the first glide is active.
        t.retarget(440.0, 4).unwrap();
        assert_close(t.origin_hz(), interrupted);
        assert_close(t.current_hz(), interrupted);
        assert_eq!(t.total_samples(), 4);
        assert_close(t.progress(), 0.0);
        assert_close(t.cents_displacement(), 0.0);
        t.advance();
        assert_close(t.progress(), 0.25);
        assert_close(t.cents_displacement(), -75.0);
    }

    #[test]
    fn telemetry_clears_when_retargeting_without_motion() {
        for duration in [0, 16] {
            let mut t = PitchTrajectory::new(440.0).unwrap();
            t.retarget(880.0, 8).unwrap();
            t.advance();
            // Both an instant jump and a same-pitch request settle immediately.
            let target = if duration == 0 { 330.0 } else { t.current_hz() };
            t.retarget(target, duration).unwrap();
            assert_settled(&t, target);
        }
    }

    #[test]
    fn telemetry_survives_a_rejected_retarget() {
        let mut t = PitchTrajectory::new(440.0).unwrap();
        t.retarget(880.0, 8).unwrap();
        t.advance();
        assert_eq!(
            t.retarget(f64::NAN, 2),
            Err(TrajectoryError::InvalidFrequency)
        );
        assert_close(t.origin_hz(), 440.0);
        assert_close(t.target_hz(), 880.0);
        assert_eq!(t.total_samples(), 8);
        assert_close(t.progress(), 0.125);
        assert_close(t.cents_displacement(), 150.0);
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
