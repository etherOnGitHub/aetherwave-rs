use crate::Phase;
use std::{f64::consts::TAU, sync::OnceLock};

/// One periodic cycle, excluding the duplicated endpoint. Power-of-two
/// lengths allow both neighbours to wrap using the same index mask.
pub struct Table<const N: usize>(pub(crate) [f32; N]);

impl<const N: usize> Table<N> {
    pub(crate) fn generate(mut sample: impl FnMut(f64) -> f32) -> Self {
        assert!(N >= 2 && N.is_power_of_two());
        Self(std::array::from_fn(|i| sample(i as f64 / N as f64)))
    }

    pub fn sine() -> Self {
        Self::generate(|p| (p * TAU).sin() as f32)
    }

    #[inline]
    pub fn sample(&self, cycles: f64) -> f32 {
        self.lookup(Phase::new(cycles))
    }

    #[inline]
    pub fn lookup(&self, phase: Phase) -> f32 {
        // High bits select the sample. The remaining bits encode the
        // interpolation fraction, with enough guard bits for f32 audio.
        let bits = N.trailing_zeros();
        let index = (phase.0 >> (64 - bits)) as usize;
        let fraction = ((phase.0 << bits) >> 40) as f32 * (1.0 / 16_777_216.0);
        let a = self.0[index];
        let b = self.0[(index + 1) & (N - 1)];
        a + (b - a) * fraction
    }
}

/// Resolve once during instrument construction. Keep the reference in
/// the instrument so rendering never has to check the initialisation lock.
pub fn shared_sine() -> &'static Table<4096> {
    static SINE: OnceLock<Table<4096>> = OnceLock::new();
    SINE.get_or_init(Table::sine)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interpolates_across_the_seam() {
        let t = Table::<4>::sine();
        for phase in [-0.125, 0.875, 1.875] {
            assert!((t.sample(phase) + 0.5).abs() < 1e-6);
        }
    }
    #[test]
    fn shared_sine_matches_reference() {
        let t = shared_sine();
        assert!(std::ptr::eq(t, shared_sine()));
        for i in -65536..65536 {
            let p = i as f64 / 65536.0;
            assert!((f64::from(t.sample(p)) - (p * TAU).sin()).abs() < 4e-7);
        }
    }
}
