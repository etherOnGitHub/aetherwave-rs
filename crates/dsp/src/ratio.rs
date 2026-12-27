use crate::Phase;

#[derive(Debug, Clone, Copy)]
pub struct RatioOscillator {
    phase: Phase,
    increment: Phase,
    ratio: f64,
}

impl RatioOscillator {
    pub fn new(ratio: f64, phase: Phase) -> Option<Self> {
        if !ratio.is_finite() || ratio <= 0.0 {
            return None;
        }

        Some(Self {
            phase,
            increment: Phase::default(),
            ratio,
        })
    }

    #[inline]
    pub const fn ratio(&self) -> f64 {
        self.ratio
    }

    #[inline]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    #[inline]
    pub fn retune(&mut self, fundamental_step: f64) -> bool {
        if !fundamental_step.is_finite() || fundamental_step <= 0.0 {
            return false;
        }

        let step = fundamental_step * self.ratio;

        if !step.is_finite() || step <= 0.0 {
            return false;
        }

        self.increment = Phase::new(step);

        true
    }

    #[inline]
    pub fn advance(&mut self) {
        self.phase.advance(self.increment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_ratios() {
        for ratio in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(RatioOscillator::new(ratio, Phase::default(),).is_none());
        }
    }

    #[test]
    fn preserves_fractional_ratio() {
        let oscillator = RatioOscillator::new(1.375, Phase::default()).unwrap();

        assert_eq!(oscillator.ratio(), 1.375);
    }

    #[test]
    fn fractional_phase_survives_fundamental_wrap() {
        let mut oscillator = RatioOscillator::new(1.5, Phase::default()).unwrap();

        // One fundamental cycle every 100 samples.
        assert!(oscillator.retune(0.01));

        for _ in 0..100 {
            oscillator.advance();
        }

        // The fundamental has completed one cycle.
        // This partial has completed one and a half.
        assert!((oscillator.phase().cycles() - 0.5).abs() < 1e-12);
    }

    #[test]
    fn retuning_preserves_audible_phase() {
        let mut oscillator = RatioOscillator::new(2.371, Phase::default()).unwrap();

        assert!(oscillator.retune(220.0 / 48_000.0));

        for _ in 0..1_337 {
            oscillator.advance();
        }

        let before = oscillator.phase();

        // Change fundamental frequency mid-cycle.
        assert!(oscillator.retune(440.0 / 48_000.0));

        assert_eq!(oscillator.phase(), before);
    }

    #[test]
    fn invalid_retune_preserves_previous_motion() {
        let mut oscillator = RatioOscillator::new(1.25, Phase::default()).unwrap();

        assert!(oscillator.retune(0.01));

        let mut reference = oscillator;

        assert!(!oscillator.retune(f64::NAN));

        oscillator.advance();
        reference.advance();

        assert_eq!(oscillator.phase(), reference.phase(),);
    }

    #[test]
    fn integer_ratio_matches_harmonic_phase() {
        let mut oscillator = RatioOscillator::new(3.0, Phase::default()).unwrap();

        // Exactly representable binary increment.
        let step = 1.0 / 1024.0;

        assert!(oscillator.retune(step));

        let mut fundamental = Phase::default();
        let increment = Phase::new(step);

        for _ in 0..100_000 {
            let expected = fundamental.harmonic(3, Phase::default());

            assert_eq!(oscillator.phase(), expected);

            oscillator.advance();
            fundamental.advance(increment);
        }
    }

    #[test]
    fn long_fractional_motion_matches_reference() {
        let ratio = std::f64::consts::SQRT_2;
        let step = 220.0 / 48_000.0;
        let frames = 480_000;

        let mut oscillator = RatioOscillator::new(ratio, Phase::default()).unwrap();

        assert!(oscillator.retune(step));

        for _ in 0..frames {
            oscillator.advance();
        }

        let expected = (step * ratio * f64::from(frames)).rem_euclid(1.0);

        let difference = (oscillator.phase().cycles() - expected).abs();

        // Account for equivalent phases across the wrap boundary.
        assert!(difference.min(1.0 - difference) < 1e-9);
    }
}
