/// One turn spans the entire u64 range. Wrapping addition implements
/// modulo one, including for negative drift and integer harmonics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Phase(pub(crate) u64);

impl Phase {
    const SCALE: f64 = 18_446_744_073_709_551_616.0;

    pub fn new(cycles: f64) -> Self {
        assert!(cycles.is_finite());
        let absolute = cycles.abs();
        let magnitude = ((absolute - absolute.floor()) * Self::SCALE) as u64;
        Self(if cycles < 0.0 {
            magnitude.wrapping_neg()
        } else {
            magnitude
        })
    }

    pub fn cycles(self) -> f64 {
        // Truncate to the 53 significant bits of f64 to avoid rounding to 1.
        (self.0 >> 11) as f64 * (2048.0 / Self::SCALE)
    }

    #[inline]
    pub fn advance(&mut self, increment: Self) {
        self.0 = self.0.wrapping_add(increment.0);
    }

    #[inline]
    pub fn harmonic(self, index: u16, offset: Self) -> Self {
        Self(self.0.wrapping_mul(u64::from(index)).wrapping_add(offset.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wraps_both_directions_and_multiple_cycles() {
        let mut p = Phase::new(-0.25);
        p.advance(Phase::new(2.5));
        assert_eq!(p.cycles(), 0.25);
        p.advance(Phase::new(-1.5));
        assert_eq!(p.cycles(), 0.75);
        assert_eq!(Phase::new(-1e-30).cycles(), 0.0);
    }

    #[test]
    fn one_day_of_drift_has_no_elapsed_time_quantisation() {
        let frames = 86400u64 * 48000;
        let rate = -0.0875 / std::f64::consts::TAU;
        let step = Phase::new(rate / 48000.);
        let mut p = Phase(step.0.wrapping_mul(frames));
        let expected = (rate * 86400.).rem_euclid(1.);
        assert!((p.cycles() - expected).abs() < 3e-10);
        p.advance(step);
        assert!(p.cycles() < expected);
    }

    #[test]
    fn slow_motion_keeps_sub_float_resolution() {
        let mut p = Phase::new(0.75);
        for _ in 0..1_000_000 {
            p.advance(Phase::new(1e-10));
        }
        assert!((p.cycles() - 0.7501).abs() < 1e-10);
    }
}
