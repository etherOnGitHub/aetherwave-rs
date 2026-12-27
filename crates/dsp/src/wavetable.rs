use crate::{Phase, Spectrum, Table, band_gain};
use std::f64::consts::TAU;

#[derive(Clone, Copy)]
pub enum Normalisation {
    Preserve,
    /// Scale all bands together so no band exceeds unity at a table entry.
    Peak,
}

struct Band<const L: usize> {
    limit: u16,
    table: Table<L>,
}

/// Compiled on the setup thread. Borrow one immutable bank from many voices.
/// Each successive band removes the upper octave of the previous spectrum.
pub struct Wavetable<const L: usize> {
    bands: Box<[Band<L>]>,
}

impl<const L: usize> Wavetable<L> {
    pub fn compile<const N: usize>(spectrum: &Spectrum<N>, policy: Normalisation) -> Self {
        let mut limit = spectrum
            .active_partials()
            .iter()
            .map(|p| p.harmonic)
            .max()
            .unwrap();
        assert!(
            usize::from(limit) < L / 2,
            "table would alias during compilation"
        );
        let mut bands = Vec::new();
        while limit > 0 {
            let table = Table::generate(|phase| {
                spectrum
                    .active_partials()
                    .iter()
                    .filter(|p| p.harmonic <= limit)
                    .map(|p| {
                        let angle = phase * f64::from(p.harmonic) + p.offset.cycles();
                        (angle * TAU).sin() * f64::from(p.amplitude)
                    })
                    .sum::<f64>() as f32
            });
            bands.push(Band { limit, table });
            limit /= 2;
        }
        if matches!(policy, Normalisation::Peak) {
            let peak = bands
                .iter()
                .flat_map(|b| &b.table.0)
                .fold(0f32, |peak, s| peak.max(s.abs()));
            if peak > 0. {
                for band in &mut bands {
                    for sample in &mut band.table.0 {
                        *sample /= peak;
                    }
                }
            }
        }
        Self {
            bands: bands.into_boxed_slice(),
        }
    }

    /// The next band is already below the fade region when this one
    /// approaches Nyquist. At most 16 bands for a u16 harmonic index.
    pub fn sample(&self, phase: Phase, step: f64) -> f32 {
        for (i, band) in self.bands.iter().enumerate() {
            let top = step.abs() * f64::from(band.limit);
            if top >= 0.5 {
                continue;
            }
            let full = band.table.lookup(phase);
            if top <= 0.45 {
                return full;
            }
            let reduced = self.bands.get(i + 1).map_or(0., |b| b.table.lookup(phase));
            return reduced + (full - reduced) * band_gain(top);
        }
        0.
    }

    /// Sample at a common phase. Opposing spectral phases can cancel.
    pub fn morph(&self, other: &Self, phase: Phase, step: f64, mix: f32) -> f32 {
        let a = self.sample(phase, step);
        let b = other.sample(phase, step);
        a + (b - a) * mix.clamp(0., 1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Modulation, Partial};
    #[test]
    fn static_compilation_and_band_transitions() {
        let spectrum = Spectrum::new([
            Partial::new(1, 0.25, Phase::default()),
            Partial::new(4, 0.5, Phase::new(0.25)),
        ]);
        let bank = Wavetable::<4096>::compile(&spectrum, Normalisation::Preserve);
        let m = [Modulation::default(); 2];
        for i in 0..20000 {
            let phase = Phase::new(i as f64 / 10000.);
            let step = i as f64 / 40000.;
            let reference = spectrum.direct(phase, &spectrum.gains(step, &m), &m);
            assert!((reference - f64::from(bank.sample(phase, step))).abs() < 3e-6);
        }
        assert_eq!(bank.sample(Phase::new(0.25), 0.5), 0.);
    }

    #[test]
    fn peak_and_phase_aligned_morph() {
        let bank = |gain| {
            Wavetable::<128>::compile(
                &Spectrum::new([Partial::new(1, gain, Phase::default())]),
                Normalisation::Peak,
            )
        };
        let a = bank(0.2);
        let b = bank(-0.4);
        let phase = Phase::new(0.25);
        assert_eq!(a.morph(&b, phase, 0.01, 0.), 1.);
        assert_eq!(a.morph(&b, phase, 0.01, 0.5), 0.);
        assert_eq!(a.morph(&b, phase, 0.01, 1.), -1.);
        assert_eq!(bank(0.).sample(phase, 0.), 0.);
    }
}
