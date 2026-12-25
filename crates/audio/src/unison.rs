use crate::voice::SpectralVoice;
use std::f32::consts::FRAC_PI_4;

const VOICE_COUNT: usize = 5;

const DETUNE: [f32; VOICE_COUNT] = [-7.0, -3.0, 0.0, 3.0, 7.0];

const PAN: [f32; VOICE_COUNT] = [-0.85, -0.4, 0.0, 0.4, 0.85];

const PHASE: [f32; VOICE_COUNT] = [0.13, 0.37, 0.0, 0.61, 0.83];

// NEW: Constant mix normalisation.
const NORMALISATION: f32 = 1.0 / VOICE_COUNT as f32;

pub struct UnisonVoice {
    voices: [SpectralVoice; VOICE_COUNT],

    left_gains: [f32; VOICE_COUNT],
    right_gains: [f32; VOICE_COUNT],
}

impl UnisonVoice {
    pub fn new(note: u8, sample_rate: f32) -> Self {
        // CHANGED: Calculate MIDI frequency once for all voices.
        let frequency = 440.0 * 2.0_f32.powf((note as f32 - 69.0) / 12.0);

        Self::from_frequency(frequency, sample_rate)
    }

    /// NEW: Construct a unison voice directly from Hz.
    pub fn from_frequency(frequency: f32, sample_rate: f32) -> Self {
        let voices = std::array::from_fn(|i| {
            SpectralVoice::from_frequency(frequency, sample_rate, DETUNE[i], PHASE[i])
        });

        // CHANGED: Calculate sine and cosine together.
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

    /// NEW: Retune every spectral voice from one fundamental.
    #[inline]
    pub fn set_frequency(&mut self, frequency: f32) {
        for voice in &mut self.voices {
            voice.set_frequency(frequency);
        }
    }

    #[inline]
    pub fn next_sample(&mut self, time: f32) -> [f32; 2] {
        let mut left = 0.0;
        let mut right = 0.0;

        for i in 0..VOICE_COUNT {
            let sample = self.voices[i].next_sample(time);

            left += sample * self.left_gains[i];
            right += sample * self.right_gains[i];
        }

        // CHANGED: Normalisation is already in the gains.
        [left, right]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // NEW: All voices retain their individual phase.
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

    // NEW: All detuning relationships survive retuning.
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

    // NEW: Verify stereo output during dynamic retuning.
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
