use aetherwave_waves::SpectralRibbon;

pub struct SpectralVoice {
    phase: f32,
    phase_increment: f32,
    ribbon: SpectralRibbon,
}

impl SpectralVoice {
    pub fn new(note: u8, sample_rate: f32) -> Self {
        Self::detuned(note, sample_rate, 0.0, 0.0)
    }

    pub fn detuned(note: u8, sample_rate: f32, cents: f32, initial_phase: f32) -> Self {
        let fundamental = 440.0 * 2.0_f32.powf((note as f32 - 69.0) / 12.0);

        let detune_ratio = 2.0_f32.powf(cents / 1200.0);

        let frequency = fundamental * detune_ratio;

        Self {
            phase: initial_phase.rem_euclid(1.0),
            phase_increment: frequency / sample_rate,
            ribbon: SpectralRibbon::default(),
        }
    }

    pub fn next_sample(&mut self, time: f32) -> f32 {
        let sample = self.ribbon.audio_sample(self.phase, time);
        self.phase += self.phase_increment;
        self.phase -= self.phase.floor();
        sample
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

            assert!((0.0..1.0).contains(&voice.phase));
        }
    }
}
