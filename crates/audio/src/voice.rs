use aetherwave_dsp::{Modulation, Partial, Phase, Spectrum, Table, shared_sine};
use std::{f64::consts::TAU, sync::OnceLock};

// The original ribbon uses radians/second. Convert once on construction.
const DRIFT: [f64; 4] = [0.4, -0.15, 0.125, -0.0875];
pub(crate) type Drift = [Modulation; 4];

/// Sample the legacy explicit time argument without building a rate schedule.
pub(crate) fn at_time(seconds: f32) -> Drift {
    DRIFT.map(|speed| Modulation::new(Phase::new((speed / TAU) * f64::from(seconds)), 0.))
}

pub(crate) fn drift(sample_rate: f32) -> Drift {
    DRIFT.map(|speed| {
        let hz = speed / TAU;
        Modulation::new(Phase::default(), hz / f64::from(sample_rate))
    })
}

fn ribbon() -> &'static Spectrum<4> {
    static RIBBON: OnceLock<Spectrum<4>> = OnceLock::new();
    // Fold master/internal gains and the final half-scale into the amplitudes.
    RIBBON.get_or_init(|| {
        Spectrum::new(
            [(3, 0.0525), (1, 0.0225), (6, 0.195), (10, 0.065)]
                .map(|(h, a)| Partial::new(h, a, Phase::default())),
        )
    })
}

pub(crate) fn midi_frequency(note: u8) -> f32 {
    440. * 2.0_f32.powf((f32::from(note) - 69.) / 12.)
}

pub struct SpectralVoice {
    phase: Phase,
    increment: Phase,
    increment_scale: f64,
    sample_rate: f32,
    gains: [f32; 4],
    spectrum: &'static Spectrum<4>,
    table: &'static Table<4096>,
}

impl SpectralVoice {
    pub fn new(note: u8, sample_rate: f32) -> Self {
        Self::detuned(note, sample_rate, 0., 0.)
    }

    pub fn detuned(note: u8, sample_rate: f32, cents: f32, initial_phase: f32) -> Self {
        Self::from_frequency(midi_frequency(note), sample_rate, cents, initial_phase)
    }

    pub fn from_frequency(
        frequency: f32,
        sample_rate: f32,
        cents: f32,
        initial_phase: f32,
    ) -> Self {
        assert!(frequency.is_finite() && frequency > 0.);
        assert!(sample_rate.is_finite() && sample_rate > 0.);
        let increment_scale = (f64::from(cents) / 1200.).exp2() / f64::from(sample_rate);
        assert!(increment_scale.is_finite() && increment_scale > 0.);
        let mut voice = Self {
            phase: Phase::new(initial_phase.into()),
            increment: Phase::default(),
            increment_scale,
            sample_rate,
            gains: [0.; 4],
            spectrum: ribbon(),
            table: shared_sine(),
        };
        voice.set_frequency(frequency);
        voice
    }

    pub fn set_frequency(&mut self, frequency: f32) {
        self.retune(frequency, &drift(self.sample_rate));
    }

    #[inline]
    pub(crate) fn retune(&mut self, frequency: f32, motion: &Drift) {
        let step = f64::from(frequency) * self.increment_scale;
        if !step.is_finite() || step <= 0. {
            return;
        }
        self.increment = Phase::new(step);
        // Use the unwrapped frequency. A step above Nyquist must never
        // masquerade as a lower pitch after fixed-point conversion.
        self.gains = self.spectrum.gains(step, motion);
    }

    pub fn phase(&self) -> f32 {
        (self.phase.cycles() as f32).min(1f32.next_down())
    }
    pub fn phase_increment(&self) -> f32 {
        self.increment.cycles() as f32
    }

    /// Standalone compatibility path. The drone shares its bounded drift instead.
    pub fn next_sample(&mut self, time: f32) -> f32 {
        self.render(&at_time(time))
    }

    #[inline]
    pub(crate) fn render(&mut self, motion: &Drift) -> f32 {
        let sample = self
            .spectrum
            .lookup(self.table, self.phase, &self.gains, motion);
        self.phase.advance(self.increment);
        sample
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_length_drift_matches_independent_analytic_waveform() {
        let mut voice = SpectralVoice::from_frequency(220., 48000., 0., 0.);
        let mut motion = drift(48000.);
        for i in 0..192000 {
            let seconds = f64::from(i) / 48000.;
            let expected: f64 = [
                (3., 0.0525, 0.4),
                (1., 0.0225, -0.15),
                (6., 0.195, 0.125),
                (10., 0.065, -0.0875),
            ]
            .into_iter()
            .map(|(harmonic, gain, speed)| gain * ((TAU * 220. * harmonic + speed) * seconds).sin())
            .sum();
            assert!((f64::from(voice.render(&motion)) - expected).abs() < 2e-7);
            for m in &mut motion {
                m.advance();
            }
        }
    }

    #[test]
    fn invalid_retunes_leave_the_last_valid_increment_unchanged() {
        let mut voice = SpectralVoice::new(57, 48000.);
        let before = voice.phase_increment();
        for hz in [f32::NAN, f32::INFINITY, -1., 0.] {
            voice.set_frequency(hz);
            assert_eq!(voice.phase_increment(), before);
        }
        voice.set_frequency(49000.);
        assert_eq!(voice.next_sample(0.5), 0.);
    }

    #[test]
    fn matches_the_original_ribbon_at_the_same_phase() {
        let reference = aetherwave_waves::SpectralRibbon::default();
        let mut voice = SpectralVoice::new(48, 48000.);
        for i in 0..48000 {
            let t = i as f32 / 48000.;
            let expected = reference.audio_sample(voice.phase(), t);
            assert!((voice.next_sample(t) - expected).abs() < 2e-6);
        }
    }

    #[test]
    fn samples_are_finite_and_bounded() {
        let mut voice = SpectralVoice::new(48, 48_000.0);

        for i in 0..48_000 {
            let time = i as f32 / 48_000.0;
            let sample = voice.next_sample(time);

            assert!(sample.is_finite());
            assert!(sample.abs() <= 1.0);
        }
    }

    #[test]
    fn phase_remains_normalised() {
        let mut voice = SpectralVoice::new(48, 48_000.0);

        for i in 0..48_000 {
            voice.next_sample(i as f32 / 48_000.0);

            assert!((0.0..1.0).contains(&voice.phase()));
        }
    }

    #[test]
    fn retuning_preserves_phase() {
        let mut voice = SpectralVoice::new(48, 48_000.0);

        for _ in 0..100 {
            voice.next_sample(0.0);
        }

        let before = voice.phase();

        voice.set_frequency(440.0);

        assert_eq!(voice.phase(), before);
    }

    #[test]
    fn retuning_updates_phase_increment() {
        let mut voice = SpectralVoice::new(48, 48_000.0);

        voice.set_frequency(440.0);

        let expected = 440.0 / 48_000.0;

        assert!((voice.phase_increment() - expected).abs() < 1e-7);
    }

    #[test]
    fn retuning_preserves_detune_ratio() {
        let mut voice = SpectralVoice::detuned(48, 48_000.0, 7.0, 0.0);

        voice.set_frequency(440.0);

        let ratio = 2.0_f32.powf(7.0 / 1200.0);
        let expected = 440.0 * ratio / 48_000.0;

        assert!((voice.phase_increment() - expected).abs() < 1e-7);
    }

    #[test]
    fn retuning_preserves_current_waveform_sample() {
        let mut voice = SpectralVoice::new(48, 48_000.0);

        for _ in 0..100 {
            voice.next_sample(0.0);
        }

        let time = 0.25;

        let before = voice
            .spectrum
            .lookup(voice.table, voice.phase, &voice.gains, &at_time(time));

        voice.set_frequency(880.0);

        let after = voice
            .spectrum
            .lookup(voice.table, voice.phase, &voice.gains, &at_time(time));

        assert_eq!(before, after);
    }

    #[test]
    fn phase_advances_at_new_frequency() {
        let mut voice = SpectralVoice::from_frequency(100.0, 48_000.0, 0.0, 0.25);

        voice.set_frequency(480.0);

        voice.next_sample(0.0);

        assert!((voice.phase() - 0.26).abs() < 1e-7);
    }

    #[test]
    fn continuously_retuned_samples_remain_finite() {
        let mut voice = SpectralVoice::new(48, 48_000.0);

        for i in 0..48_000 {
            let progress = i as f32 / 48_000.0;

            let frequency = 220.0 + progress * 220.0;

            voice.set_frequency(frequency);

            let sample = voice.next_sample(progress);

            assert!(sample.is_finite());
            assert!(sample.abs() <= 1.0);
            assert!((0.0..1.0).contains(&voice.phase()));
        }
    }
}
