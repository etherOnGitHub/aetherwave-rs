#[derive(Debug, Clone, Copy)]
pub struct OctaveTrajectory {
    current: f64,
    target: f64,
    multiplier: f64,
    remaining: u32,
}

impl OctaveTrajectory {
    pub fn new(offset: i8) -> Self {
        let ratio = 2.0_f64.powi(i32::from(offset));

        Self {
            current: ratio,
            target: ratio,
            multiplier: 1.0,
            remaining: 0,
        }
    }

    pub fn retarget(&mut self, offset: i8, samples: u32) {
        let target = 2.0_f64.powi(i32::from(offset));

        if samples == 0 || target == self.current {
            self.current = target;
            self.target = target;
            self.multiplier = 1.0;
            self.remaining = 0;
            return;
        }

        let distance = target.ln() - self.current.ln();

        self.multiplier = (distance / f64::from(samples)).exp();
        self.target = target;
        self.remaining = samples;
    }

    #[inline]
    pub fn advance(&mut self) -> f64 {
        if self.remaining == 0 {
            return self.current;
        }

        self.remaining -= 1;

        if self.remaining == 0 {
            self.current = self.target;
            self.multiplier = 1.0;
        } else {
            self.current *= self.multiplier
        }

        self.current
    }

    #[inline]
    pub const fn current(&self) -> f64 {
        self.current
    }

    #[inline]
    pub const fn target(&self) -> f64 {
        self.target
    }

    #[inline]
    pub const fn is_active(&self) -> bool {
        self.remaining != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_octave_produces_correct_ratio() {
        let octave = OctaveTrajectory::new(-2);

        assert_eq!(octave.current(), 0.25);
        assert_eq!(octave.target(), 0.25);
        assert!(!octave.is_active());
    }

    #[test]
    fn octave_glide_reaches_exact_destination() {
        let mut octave = OctaveTrajectory::new(-2);

        octave.retarget(-1, 48_000);

        for _ in 0..48_000 {
            octave.advance();
        }

        assert_eq!(octave.current(), 0.5);
        assert!(!octave.is_active());
    }

    #[test]
    fn octave_midpoint_is_logarithmically_correct() {
        let mut octave = OctaveTrajectory::new(0);

        octave.retarget(1, 1_000);

        for _ in 0..500 {
            octave.advance();
        }

        let expected = std::f64::consts::SQRT_2;

        assert!((octave.current() - expected).abs() < 1e-10);
    }

    #[test]
    fn interrupted_glide_preserves_continuity() {
        let mut octave = OctaveTrajectory::new(-2);

        octave.retarget(0, 1_000);

        for _ in 0..350 {
            octave.advance();
        }

        let audible = octave.current();

        // Redirect while the previous transition is active.
        octave.retarget(-1, 500);

        // Retargeting must preserve the instantaneous ratio.
        assert_eq!(octave.current(), audible);

        for _ in 0..500 {
            octave.advance();
        }

        assert_eq!(octave.current(), 0.5);
    }

    #[test]
    fn zero_duration_snaps_immediately() {
        let mut octave = OctaveTrajectory::new(-2);

        octave.retarget(1, 0);

        assert_eq!(octave.current(), 2.0);
        assert!(!octave.is_active());
    }

    #[test]
    fn descending_glide_is_monotonic() {
        let mut octave = OctaveTrajectory::new(1);

        octave.retarget(-2, 48_000);

        let mut previous = octave.current();

        for _ in 0..48_000 {
            let current = octave.advance();

            assert!(current <= previous);

            previous = current;
        }

        assert_eq!(octave.current(), 0.25);
    }

    #[test]
    fn settled_trajectory_remains_stationary() {
        let mut octave = OctaveTrajectory::new(-1);

        for _ in 0..100_000 {
            assert_eq!(octave.advance(), 0.5);
        }
    }
}
