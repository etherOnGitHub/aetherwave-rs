use crate::{Phase, Table};
use std::f64::consts::TAU;

/// The upper tenth of the Nyquist band is a smooth transition to silence.
/// Input is cycles per sample, including local detune and phase velocity.
#[inline]
pub fn band_gain(step: f64) -> f32 {
    let x = ((0.5 - step.abs()) * 20.0).clamp(0.0, 1.0);
    (x * x * (3.0 - 2.0 * x)) as f32
}

#[derive(Clone, Copy)]
pub struct Partial {
    pub(crate) harmonic: u16,
    pub(crate) amplitude: f32,
    pub(crate) offset: Phase,
}

impl Partial {
    pub fn new(harmonic: u16, amplitude: f32, offset: Phase) -> Self {
        assert!(harmonic > 0 && amplitude.is_finite());
        Self {
            harmonic,
            amplitude,
            offset,
        }
    }
}

/// Independent linear phase motion, shared by oscillators with the same
/// timbre. A signed rate is retained for the Nyquist calculation.
#[derive(Clone, Copy, Default)]
pub struct Modulation {
    phase: Phase,
    increment: Phase,
    rate: f64,
}

impl Modulation {
    pub fn new(phase: Phase, cycles_per_sample: f64) -> Self {
        Self {
            phase,
            increment: Phase::new(cycles_per_sample),
            rate: cycles_per_sample,
        }
    }

    pub fn advance(&mut self) {
        self.phase.advance(self.increment);
    }
}

pub struct Spectrum<const N: usize>(pub(crate) [Partial; N]);

impl<const N: usize> Spectrum<N> {
    pub fn new(partials: [Partial; N]) -> Self {
        assert!(
            N > 0
                && partials
                    .iter()
                    .map(|p| p.amplitude.abs())
                    .sum::<f32>()
                    .is_finite()
        );
        Self(partials)
    }

    /// Cache on pitch or modulation-rate changes. The instantaneous phase
    /// can continue to evolve without recalculating the gains.
    pub fn gains(&self, step: f64, modulation: &[Modulation; N]) -> [f32; N] {
        std::array::from_fn(|i| {
            let p = self.0[i];
            p.amplitude * band_gain(step * f64::from(p.harmonic) + modulation[i].rate)
        })
    }

    /// Mathematical reference, including the same band policy as lookup.
    pub fn direct(&self, phase: Phase, gains: &[f32; N], modulation: &[Modulation; N]) -> f64 {
        self.0
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let angle = phase.cycles() * f64::from(p.harmonic)
                    + p.offset.cycles()
                    + modulation[i].phase.cycles();
                (TAU * angle).sin() * f64::from(gains[i])
            })
            .sum()
    }

    #[inline]
    pub fn lookup<const L: usize>(
        &self,
        table: &Table<L>,
        phase: Phase,
        gains: &[f32; N],
        modulation: &[Modulation; N],
    ) -> f32 {
        let mut sum = 0.0;
        for (i, partial) in self.0.iter().enumerate() {
            let mut angle = phase.harmonic(partial.harmonic, partial.offset);
            angle.advance(modulation[i].phase);
            sum += table.lookup(angle) * gains[i];
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared_sine;

    #[test]
    fn evolving_partials_match_direct_synthesis() {
        let s = Spectrum::new([
            Partial::new(3, 0.7, Phase::new(0.2)),
            Partial::new(10, -0.2, Phase::default()),
        ]);
        let mut m = [
            Modulation::new(Phase::default(), -0.00001),
            Modulation::new(Phase::default(), 0.00003),
        ];
        let g = s.gains(0.01, &m);
        let table = shared_sine();
        for i in 0..20000 {
            let phase = Phase::new(i as f64 * 0.01);
            assert!(
                (s.direct(phase, &g, &m) - f64::from(s.lookup(table, phase, &g, &m))).abs() < 5e-7
            );
            for p in &mut m {
                p.advance();
            }
        }
    }

    #[test]
    fn suppresses_folded_tone_and_preserves_fundamental() {
        // At 48 kHz the tenth harmonic of 3 kHz folds to 18 kHz.
        let s = Spectrum::new([
            Partial::new(1, 0.5, Phase::default()),
            Partial::new(10, 0.5, Phase::default()),
        ]);
        let m = [Modulation::default(); 2];
        let g = s.gains(3000. / 48000., &m);
        let bin = |hz: f64| {
            let mut re = 0.;
            let mut im = 0.;
            for i in 0..4096 {
                let time = i as f64 / 48000.;
                let y = f64::from(s.lookup(shared_sine(), Phase::new(time * 3000.), &g, &m));
                let (sin, cos) = (TAU * hz * time).sin_cos();
                re += y * cos;
                im += y * sin;
            }
            re.hypot(im) / 2048.
        };
        assert!(bin(18000.) < 1e-7);
        assert!((bin(3000.) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn considers_modulation_and_signed_rates() {
        let s = Spectrum::new([Partial::new(1, 1., Phase::default())]);
        let m = [Modulation::new(Phase::default(), 0.025)];
        assert_eq!(s.gains(0.475, &m), [0.]);
        assert!((band_gain(-0.475) - 0.5).abs() < 1e-6);
        assert_eq!(band_gain(0.4), 1.);
    }
}
