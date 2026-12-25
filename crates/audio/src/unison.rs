use crate::voice::SpectralVoice;
use std::f32::consts::FRAC_PI_4;

const VOICE_COUNT: usize = 5;

const DETUNE: [f32; VOICE_COUNT] = [-7.0, -3.0, 0.0, 3.0, 7.0];

const PAN: [f32; VOICE_COUNT] = [-0.85, -0.4, 0.0, 0.4, 0.85];

const PHASE: [f32; VOICE_COUNT] = [0.13, 0.37, 0.0, 0.61, 0.83];

pub struct UnisonVoice {
    voices: [SpectralVoice; VOICE_COUNT],

    left_gains: [f32; VOICE_COUNT],
    right_gains: [f32; VOICE_COUNT],
}

impl UnisonVoice {
    pub fn new(note: u8, sample_rate: f32) -> Self {
        let voices =
            std::array::from_fn(|i| SpectralVoice::detuned(note, sample_rate, DETUNE[i], PHASE[i]));

        let left_gains = std::array::from_fn(|i| {
            let angle = (PAN[i] + 1.0) * FRAC_PI_4;
            angle.cos()
        });

        let right_gains = std::array::from_fn(|i| {
            let angle = (PAN[i] + 1.0) * FRAC_PI_4;
            angle.sin()
        });

        Self {
            voices,
            left_gains,
            right_gains,
        }
    }

    pub fn next_sample(&mut self, time: f32) -> [f32; 2] {
        let mut left = 0.0;
        let mut right = 0.0;

        for i in 0..VOICE_COUNT {
            let sample = self.voices[i].next_sample(time);

            left += sample * self.left_gains[i];
            right += sample * self.right_gains[i];
        }

        let normalisation = 1.0 / VOICE_COUNT as f32;

        [left * normalisation, right * normalisation]
    }
}
