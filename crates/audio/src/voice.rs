use crate::{
    fractional::FractionalBank,
    profile::{
        ACTIVE_ENVELOPE, ACTIVE_PARTIALS, AudioPartial, FRACTIONAL_PARTIALS, FractionalPartial,
        MAX_PARTIALS, PARTIAL_COUNT,
    },
};
use aetherwave_dsp::{Modulation, Partial, Phase, Spectrum, Table, shared_sine};
use std::{f64::consts::TAU, sync::Arc};

pub(crate) type Drift = [Modulation; PARTIAL_COUNT];

pub(crate) fn at_time(seconds: f32) -> Drift {
    ACTIVE_PARTIALS.map(|partial| {
        let hz = partial.drift / TAU;

        Modulation::new(Phase::new(hz * f64::from(seconds)), 0.0)
    })
}

#[cfg(test)]
pub(crate) fn drift(sample_rate: f32) -> Drift {
    ACTIVE_PARTIALS.map(|partial| {
        let hz = partial.drift / TAU;
        Modulation::new(Phase::default(), hz / f64::from(sample_rate))
    })
}

fn build_spectrum(profile: &[AudioPartial]) -> Option<Spectrum<MAX_PARTIALS>> {
    if profile.is_empty() || profile.len() > MAX_PARTIALS {
        return None;
    }

    let silent = Partial::new(1, 0.0, Phase::default());

    let mut partials = [silent; MAX_PARTIALS];

    for (destination, source) in partials.iter_mut().zip(profile) {
        *destination = Partial::new(
            source.harmonic,
            source.amplitude,
            Phase::new(f64::from(source.phase)),
        );
    }
    Spectrum::with_count(partials, profile.len())
}

// Compile once per instrument. Only phases and gains vary between oscillators.
pub(crate) struct Profile {
    spectrum: Option<Spectrum<MAX_PARTIALS>>,
    pub motion: Box<[Modulation]>,
    pub fractional: Box<[FractionalPartial]>,
}

impl Profile {
    pub fn active(rate: f32) -> Arc<Self> {
        // The static preset owns its envelope. Other banks arrive already shaped.
        let mut harmonics = ACTIVE_PARTIALS;
        let mut fractional = FRACTIONAL_PARTIALS;
        for p in &mut harmonics {
            p.amplitude = ACTIVE_ENVELOPE.apply(p.harmonic.into(), p.amplitude);
        }
        for p in &mut fractional {
            p.amplitude = ACTIVE_ENVELOPE.apply(p.ratio, p.amplitude);
        }
        Self::prepare(rate, &harmonics, &fractional).expect("valid default instrument")
    }

    pub fn prepare(
        rate: f32,
        harmonics: &[AudioPartial],
        fractional: &[FractionalPartial],
    ) -> Option<Arc<Self>> {
        let count = harmonics.len().checked_add(fractional.len())?;
        if !(1..=MAX_PARTIALS).contains(&count)
            || !rate.is_finite()
            || rate <= 0.0
            || harmonics
                .iter()
                .any(|p| p.harmonic == 0 || !p.phase.is_finite() || !p.drift.is_finite())
            || fractional.iter().any(|p| {
                !p.ratio.is_finite()
                    || p.ratio <= 0.0
                    || !p.phase.is_finite()
                    || !p.drift.is_finite()
            })
            || !harmonics
                .iter()
                .map(|p| p.amplitude.abs())
                .chain(fractional.iter().map(|p| p.amplitude.abs()))
                .sum::<f32>()
                .is_finite()
        {
            return None;
        }
        let motion = harmonics
            .iter()
            .map(|p| Modulation::new(Phase::default(), p.drift / TAU / f64::from(rate)))
            .collect();
        Some(Arc::new(Self {
            spectrum: build_spectrum(harmonics),
            motion,
            fractional: fractional.into(),
        }))
    }
}

pub(crate) fn midi_frequency(note: u8) -> f32 {
    440. * 2.0_f32.powf((f32::from(note) - 69.) / 12.)
}

pub struct SpectralVoice {
    phase: Phase,
    increment: Phase,
    increment_scale: f64,
    gains: [f32; MAX_PARTIALS],
    profile: Arc<Profile>,
    table: &'static Table<4096>,
    fractional: FractionalBank,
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
        Self::prepared(
            frequency,
            sample_rate,
            cents,
            initial_phase,
            Profile::active(sample_rate),
        )
    }

    pub(crate) fn prepared(
        frequency: f32,
        sample_rate: f32,
        cents: f32,
        initial_phase: f32,
        profile: Arc<Profile>,
    ) -> Self {
        assert!(frequency.is_finite() && frequency > 0.);
        assert!(sample_rate.is_finite() && sample_rate > 0.);
        let increment_scale = (f64::from(cents) / 1200.).exp2() / f64::from(sample_rate);
        assert!(increment_scale.is_finite() && increment_scale > 0.);
        let mut voice = Self {
            phase: Phase::new(initial_phase.into()),
            increment: Phase::default(),
            increment_scale,
            gains: [0.; MAX_PARTIALS],

            table: shared_sine(),
            fractional: FractionalBank::new(&profile.fractional, sample_rate, initial_phase),
            profile,
        };
        voice.set_frequency(frequency);
        voice
    }

    pub fn set_frequency(&mut self, frequency: f32) {
        let step = f64::from(frequency) * self.increment_scale;
        if !step.is_finite() || step <= 0. {
            return;
        }
        self.increment = Phase::new(step);
        if let Some(spectrum) = &self.profile.spectrum {
            spectrum.write_gains(step, &self.profile.motion, &mut self.gains);
        }
        self.fractional.retune(step);
    }

    pub fn phase(&self) -> f32 {
        (self.phase.cycles() as f32).min(1f32.next_down())
    }
    pub fn phase_increment(&self) -> f32 {
        self.increment.cycles() as f32
    }

    pub fn next_sample(&mut self, time: f32) -> f32 {
        self.render(&at_time(time))
    }

    #[inline]
    pub(crate) fn render(&mut self, motion: &[Modulation]) -> f32 {
        let harmonic = self.profile.spectrum.as_ref().map_or(0., |s| {
            s.lookup(self.table, self.phase, &self.gains, motion)
        });
        let fractional = self.fractional.render(self.table);

        self.phase.advance(self.increment);

        harmonic + fractional
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analytic_sample(cycles: f64, seconds: f64) -> f64 {
        let harmonic: f64 = ACTIVE_PARTIALS
            .iter()
            .map(|p| {
                let phase = TAU * (cycles * f64::from(p.harmonic) + f64::from(p.phase));
                let amplitude = ACTIVE_ENVELOPE.apply(f64::from(p.harmonic), p.amplitude);
                f64::from(amplitude) * (phase + p.drift * seconds).sin()
            })
            .sum();

        let fractional: f64 = FRACTIONAL_PARTIALS
            .iter()
            .map(|p| {
                let phase = TAU * (cycles * p.ratio + f64::from(p.phase));
                let amplitude = ACTIVE_ENVELOPE.apply(p.ratio, p.amplitude);
                f64::from(amplitude) * (phase + p.drift * seconds).sin()
            })
            .sum();

        harmonic + fractional
    }

    #[test]
    fn full_length_drift_matches_independent_analytic_waveform() {
        let mut voice = SpectralVoice::from_frequency(220., 48000., 0., 0.);
        let mut motion = drift(48000.);
        for i in 0..192000 {
            let seconds = f64::from(i) / 48000.;
            let expected = analytic_sample(220. * seconds, seconds);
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
    fn matches_active_profile_across_fundamental_wraps() {
        let sample_rate = 48_000.0_f32;
        let frequency = midi_frequency(48);

        let mut voice = SpectralVoice::new(48, sample_rate);

        for i in 0..48_000 {
            let seconds = f64::from(i) / f64::from(sample_rate);

            // Preserve the completed fundamental cycles.
            let cycles = f64::from(frequency) * seconds;

            let expected = analytic_sample(cycles, seconds) as f32;

            let actual = voice.next_sample(seconds as f32);

            assert!(
                (actual - expected).abs() < 2e-6,
                "Reference mismatch at sample {i}"
            );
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

        let before = voice.profile.spectrum.as_ref().unwrap().lookup(
            voice.table,
            voice.phase,
            &voice.gains,
            &at_time(time),
        );

        voice.set_frequency(880.0);

        let after = voice.profile.spectrum.as_ref().unwrap().lookup(
            voice.table,
            voice.phase,
            &voice.gains,
            &at_time(time),
        );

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

    #[test]
    fn audio_spectrum_supports_full_capacity() {
        let partial = AudioPartial::new(1, 0.01, 0.0, 0.0);

        let profile = [partial; MAX_PARTIALS];

        let spectrum = build_spectrum(&profile).unwrap();

        assert_eq!(spectrum.capacity(), 128);
        assert_eq!(spectrum.active_count(), 128);
    }

    #[test]
    fn audio_spectrum_preserves_active_profile_length() {
        let profile = Profile::active(48000.);
        let spectrum = profile.spectrum.as_ref().unwrap();

        assert_eq!(spectrum.capacity(), MAX_PARTIALS);
        assert_eq!(spectrum.active_count(), ACTIVE_PARTIALS.len());
    }

    #[test]
    fn audio_spectrum_rejects_invalid_lengths() {
        let partial = AudioPartial::new(1, 0.01, 0.0, 0.0);

        let oversized = [partial; MAX_PARTIALS + 1];

        assert!(build_spectrum(&[]).is_none());
        assert!(build_spectrum(&oversized).is_none());
    }

    #[test]
    fn every_supported_profile_length_can_be_compiled() {
        let partial = AudioPartial::new(1, 0.01, 0.0, 0.0);

        let profile = [partial; MAX_PARTIALS];

        for count in 1..=MAX_PARTIALS {
            let spectrum = build_spectrum(&profile[..count]).unwrap();

            assert_eq!(spectrum.active_count(), count);
            assert_eq!(spectrum.capacity(), MAX_PARTIALS);
        }
    }

    #[test]
    fn full_capacity_spectrum_produces_finite_audio() {
        let profile: [AudioPartial; MAX_PARTIALS] =
            std::array::from_fn(|i| AudioPartial::new((i + 1) as u16, 0.005, 0.0, 0.0));

        let spectrum = build_spectrum(&profile).unwrap();

        let modulation = [Modulation::default(); MAX_PARTIALS];

        let gains = spectrum.gains(110.0 / 48_000.0, &modulation);

        for i in 0..1_000 {
            let phase = Phase::new(f64::from(i) / 1_000.0);

            let sample = spectrum.lookup(shared_sine(), phase, &gains, &modulation);

            assert!(sample.is_finite());
        }
    }
}
