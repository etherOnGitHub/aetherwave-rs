use crate::voice::{Profile, SpectralVoice, at_time, midi_frequency};
use std::f32::consts::FRAC_PI_4;

const VOICE_COUNT: usize = 5;

const DETUNE: [f32; VOICE_COUNT] = [-7.0, -3.0, 0.0, 3.0, 7.0];

const PAN: [f32; VOICE_COUNT] = [-0.85, -0.4, 0.0, 0.4, 0.85];

const PHASE: [f32; VOICE_COUNT] = [0.13, 0.37, 0.0, 0.61, 0.83];

const NORMALISATION: f32 = 1.0 / VOICE_COUNT as f32;

pub struct UnisonVoice {
    voices: [SpectralVoice; VOICE_COUNT],

    left_gains: [f32; VOICE_COUNT],
    right_gains: [f32; VOICE_COUNT],
}

impl UnisonVoice {
    pub fn new(note: u8, sample_rate: f32) -> Self {
        let frequency = midi_frequency(note);

        Self::from_frequency(frequency, sample_rate)
    }

    pub fn from_frequency(frequency: f32, sample_rate: f32) -> Self {
        Self::prepared(frequency, sample_rate, &Profile::active(sample_rate))
    }

    pub(crate) fn prepared(
        frequency: f32,
        sample_rate: f32,
        profile: &std::sync::Arc<Profile>,
    ) -> Self {
        let voices = std::array::from_fn(|i| {
            SpectralVoice::prepared(frequency, sample_rate, DETUNE[i], PHASE[i], profile.clone())
        });

        // Normalisation is incorporated into the gains.
        let gains: [(f32, f32); VOICE_COUNT] = std::array::from_fn(|i| {
            let angle = (PAN[i] + 1.0) * FRAC_PI_4;

            let (sin, cos) = angle.sin_cos();

            (cos * NORMALISATION, sin * NORMALISATION)
        });

        let left_gains = std::array::from_fn(|i| gains[i].0);

        let right_gains = std::array::from_fn(|i| gains[i].1);

        Self {
            voices,

            left_gains,
            right_gains,
        }
    }

    #[inline]
    pub fn set_frequency(&mut self, frequency: f32) {
        for voice in &mut self.voices {
            voice.set_frequency(frequency);
        }
    }

    #[inline]
    pub fn next_sample(&mut self, time: f32) -> [f32; 2] {
        self.render(&at_time(time))
    }

    #[inline]
    pub(crate) fn render(&mut self, motion: &[aetherwave_dsp::Modulation]) -> [f32; 2] {
        let mut left = 0.0;
        let mut right = 0.0;

        for i in 0..VOICE_COUNT {
            let sample = self.voices[i].render(motion);

            left += sample * self.left_gains[i];
            right += sample * self.right_gains[i];
        }

        [left, right]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retuning_preserves_all_voice_phases() {
        let mut voice = UnisonVoice::new(48, 48_000.0);

        for _ in 0..100 {
            voice.next_sample(0.0);
        }

        let before: [f32; VOICE_COUNT] = std::array::from_fn(|i| voice.voices[i].phase());

        voice.set_frequency(440.0);

        for (i, spectral_voice) in voice.voices.iter().enumerate() {
            assert_eq!(spectral_voice.phase(), before[i]);
        }
    }

    #[test]
    fn retuning_preserves_unison_detuning() {
        let mut voice = UnisonVoice::new(48, 48_000.0);

        voice.set_frequency(440.0);

        for (i, spectral_voice) in voice.voices.iter().enumerate() {
            let ratio = 2.0_f32.powf(DETUNE[i] / 1200.0);

            let expected = 440.0 * ratio / 48_000.0;

            assert!((spectral_voice.phase_increment() - expected).abs() < 1e-7);
        }
    }

    #[test]
    fn retuned_stereo_output_is_finite_and_bounded() {
        let mut voice = UnisonVoice::new(48, 48_000.0);

        for i in 0..48_000 {
            let time = i as f32 / 48_000.0;

            voice.set_frequency(220.0 + time * 220.0);

            let [left, right] = voice.next_sample(time);

            assert!(left.is_finite());
            assert!(right.is_finite());

            assert!(left.abs() <= 1.0);
            assert!(right.abs() <= 1.0);
        }
    }
}
