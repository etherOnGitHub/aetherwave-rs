use crate::{Phase, Table};
use std::f64::consts::TAU;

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

pub struct Spectrum<const N: usize> {
    partials: [Partial; N],
    active_count: usize,
}

impl<const N: usize> Spectrum<N> {
    pub fn new(partials: [Partial; N]) -> Self {
        Self::with_count(partials, N).expect("Spectrum must contain valid active partials")
    }

    pub fn with_count(partials: [Partial; N], active_count: usize) -> Option<Self> {
        if active_count == 0 || active_count > N {
            return None;
        }

        let amplitude_sum = partials[..active_count]
            .iter()
            .map(|partial| partial.amplitude.abs())
            .sum::<f32>();

        if !amplitude_sum.is_finite() {
            return None;
        }

        Some(Self {
            partials,
            active_count,
        })
    }

    pub const fn capacity(&self) -> usize {
        N
    }

    pub const fn active_count(&self) -> usize {
        self.active_count
    }

    pub fn gains(&self, step: f64, modulation: &[Modulation]) -> [f32; N] {
        let mut gains = [0.0; N];
        self.write_gains(step, modulation, &mut gains);
        gains
    }

    #[inline]
    pub fn write_gains(&self, step: f64, modulation: &[Modulation], gains: &mut [f32; N]) {
        assert!(modulation.len() >= self.active_count);
        for (i, partial) in self.active_partials().iter().enumerate() {
            let frequency_step = step * f64::from(partial.harmonic) + modulation[i].rate;

            gains[i] = partial.amplitude * band_gain(frequency_step);
        }
    }

    pub fn direct(&self, phase: Phase, gains: &[f32; N], modulation: &[Modulation]) -> f64 {
        assert!(modulation.len() >= self.active_count);
        self.active_partials()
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
        modulation: &[Modulation],
    ) -> f32 {
        assert!(modulation.len() >= self.active_count);
        let mut sum = 0.0;
        for (i, partial) in self.active_partials().iter().enumerate() {
            let mut angle = phase.harmonic(partial.harmonic, partial.offset);
            angle.advance(modulation[i].phase);
            sum += table.lookup(angle) * gains[i];
        }
        sum
    }

    #[inline]
    pub fn active_partials(&self) -> &[Partial] {
        &self.partials[..self.active_count]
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

    #[test]
    fn spectrum_supports_variable_partial_counts() {
        let partial = Partial::new(1, 1.0, Phase::default());

        for count in 1..=128 {
            let spectrum = Spectrum::with_count([partial; 128], count).unwrap();

            assert_eq!(spectrum.capacity(), 128);
            assert_eq!(spectrum.active_count(), count);
            assert_eq!(spectrum.active_partials().len(), count);
        }
    }

    #[test]
    fn spectrum_rejects_invalid_active_counts() {
        let partial = Partial::new(1, 1.0, Phase::default());

        assert!(Spectrum::with_count([partial; 128], 0).is_none());

        assert!(Spectrum::with_count([partial; 128], 129).is_none());
    }

    #[test]
    fn inactive_partials_do_not_contribute_to_output() {
        let fundamental = Partial::new(1, 1.0, Phase::default());

        // Deliberately loud inactive components.
        let unused = Partial::new(3, 100.0, Phase::default());

        let mut partials = [unused; 128];
        partials[0] = fundamental;

        let spectrum = Spectrum::with_count(partials, 1).unwrap();

        let phase = Phase::new(0.25);
        let modulation = [Modulation::default(); 128];

        let gains = [1.0; 128];

        let sample = spectrum.lookup(shared_sine(), phase, &gains, &modulation);

        assert!((sample - 1.0).abs() < 1e-6);
    }

    #[test]
    fn inactive_gain_slots_remain_unmodified() {
        let partial = Partial::new(1, 0.5, Phase::default());

        let spectrum = Spectrum::with_count([partial; 128], 4).unwrap();

        let modulation = [Modulation::default(); 128];

        // Sentinel values reveal unnecessary writes.
        let mut gains = [-1.0; 128];

        spectrum.write_gains(0.01, &modulation, &mut gains);

        assert!(gains[..4].iter().all(|&gain| gain == 0.5));
        assert!(gains[4..].iter().all(|&gain| gain == -1.0));
    }

    #[test]
    fn larger_capacity_preserves_identical_output() {
        let partial = Partial::new(1, 0.25, Phase::default());

        let small = Spectrum::new([partial; 4]);

        let large = Spectrum::with_count([partial; 128], 4).unwrap();

        let small_motion = [Modulation::default(); 4];
        let large_motion = [Modulation::default(); 128];

        let small_gains = small.gains(0.01, &small_motion);
        let large_gains = large.gains(0.01, &large_motion);

        for i in 0..1_000 {
            let phase = Phase::new(i as f64 / 1_000.0);

            let a = small.lookup(shared_sine(), phase, &small_gains, &small_motion);

            let b = large.lookup(shared_sine(), phase, &large_gains, &large_motion);

            assert_eq!(a, b);
        }
    }
}
