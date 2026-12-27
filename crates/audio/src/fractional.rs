use crate::profile::FractionalPartial;

use aetherwave_dsp::{Phase, RatioOscillator, Table, band_gain};

use std::f64::consts::TAU;

pub(crate) struct FractionalBank {
    oscillators: Box<[RatioOscillator]>,
    drift: Box<[Phase]>,
    drift_steps: Box<[Phase]>,
    drift_rates: Box<[f64]>,
    amplitudes: Box<[f32]>,
    gains: Box<[f32]>,
}

impl FractionalBank {
    pub fn new(partials: &[FractionalPartial], sample_rate: f32, initial_phase: f32) -> Self {
        assert!(sample_rate.is_finite() && sample_rate > 0.0);

        let oscillators = partials
            .iter()
            .map(|partial| {
                let phase =
                    Phase::new(f64::from(initial_phase) * partial.ratio + f64::from(partial.phase));

                RatioOscillator::new(partial.ratio, phase)
                    .expect("Fractional ratio must be positive and finite")
            })
            .collect();
        let drift_rates: Box<[f64]> = partials
            .iter()
            .map(|partial| partial.drift / TAU / f64::from(sample_rate))
            .collect();

        let drift_steps = drift_rates.iter().copied().map(Phase::new).collect();

        Self {
            oscillators,
            drift: vec![Phase::default(); partials.len()].into_boxed_slice(),
            drift_steps,
            drift_rates,
            amplitudes: partials.iter().map(|partial| partial.amplitude).collect(),
            gains: vec![0.0; partials.len()].into_boxed_slice(),
        }
    }

    #[inline]
    pub fn retune(&mut self, fundamental_step: f64) {
        if !fundamental_step.is_finite() || fundamental_step <= 0.0 {
            return;
        }

        for i in 0..self.oscillators.len() {
            let oscillator = &mut self.oscillators[i];
            let step = fundamental_step * oscillator.ratio();

            if !oscillator.retune(fundamental_step) {
                self.gains[i] = 0.0;
                continue;
            }

            let effective_step = step + self.drift_rates[i];

            self.gains[i] = self.amplitudes[i] * band_gain(effective_step);
        }
    }

    #[inline]
    pub fn render<const L: usize>(&mut self, table: &Table<L>) -> f32 {
        let mut sample = 0.0;

        for i in 0..self.oscillators.len() {
            let oscillator = &mut self.oscillators[i];
            let mut phase = oscillator.phase();

            phase.advance(self.drift[i]);

            if self.gains[i] != 0.0 {
                sample += table.lookup(phase) * self.gains[i];
            }
            oscillator.advance();

            self.drift[i].advance(self.drift_steps[i]);
        }
        sample
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aetherwave_dsp::shared_sine;

    #[test]
    fn fractional_bank_generates_audible_output() {
        let profile = [FractionalPartial::new(1.5, 0.5, 0.0, 0.25)];

        let mut bank = FractionalBank::new(&profile, 48_000.0, 0.0);

        bank.retune(220.0 / 48_000.0);

        let sample = bank.render(shared_sine());

        assert!((sample - 0.5).abs() < 1e-6);
    }

    #[test]
    fn fractional_bank_suppresses_above_nyquist() {
        let profile = [FractionalPartial::new(2.5, 1.0, 0.0, 0.25)];

        let mut bank = FractionalBank::new(&profile, 48_000.0, 0.0);

        bank.retune(10_000.0 / 48_000.0);

        for _ in 0..1_000 {
            assert_eq!(bank.render(shared_sine()), 0.0);
        }
    }

    #[test]
    fn fractional_retuning_preserves_phase() {
        let profile = [FractionalPartial::new(2.371, 0.2, 0.0, 0.0)];

        let mut bank = FractionalBank::new(&profile, 48_000.0, 0.0);

        bank.retune(220.0 / 48_000.0);

        for _ in 0..137 {
            bank.render(shared_sine());
        }

        let before = bank.oscillators[0].phase();

        bank.retune(440.0 / 48_000.0);

        assert_eq!(bank.oscillators[0].phase(), before,);
    }

    #[test]
    fn empty_fractional_bank_is_silent() {
        let mut bank = FractionalBank::new(&[], 48_000.0, 0.0);

        bank.retune(220.0 / 48_000.0);

        assert_eq!(bank.render(shared_sine()), 0.0);
    }
}
