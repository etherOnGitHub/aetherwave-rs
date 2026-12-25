use aetherwave_waves::SpectralRibbon;

pub struct SpectralVoice {
    phase: f32,
    phase_increment: f32,

    // NEW: Combined detune ratio and reciprocal sample rate.
    phase_increment_scale: f32,

    ribbon: SpectralRibbon,
}

impl SpectralVoice {
    pub fn new(note: u8, sample_rate: f32) -> Self {
        Self::detuned(note, sample_rate, 0.0, 0.0)
    }

    pub fn detuned(note: u8, sample_rate: f32, cents: f32, initial_phase: f32) -> Self {
        // CHANGED: Delegate MIDI conversion to the Hz constructor.
        let fundamental = 440.0 * 2.0_f32.powf((note as f32 - 69.0) / 12.0);

        Self::from_frequency(fundamental, sample_rate, cents, initial_phase)
    }

    /// NEW: Construct directly from a fundamental frequency.
    pub fn from_frequency(
        frequency: f32,
        sample_rate: f32,
        cents: f32,
        initial_phase: f32,
    ) -> Self {
        // Calculate detuning once during construction.
        let detune_ratio = 2.0_f32.powf(cents / 1200.0);

        // Combine two constant coefficients.
        let phase_increment_scale = detune_ratio / sample_rate;

        Self {
            phase: initial_phase.rem_euclid(1.0),

            phase_increment: frequency * phase_increment_scale,

            phase_increment_scale,

            ribbon: SpectralRibbon::default(),
        }
    }

    /// NEW: Retune without modifying oscillator phase.
    #[inline]
    pub fn set_frequency(&mut self, frequency: f32) {
        self.phase_increment = frequency * self.phase_increment_scale;
    }

    /// NEW: Retrieve the current normalised phase.
    #[inline]
    pub const fn phase(&self) -> f32 {
        self.phase
    }

    /// NEW: Retrieve the current phase increment.
    #[inline]
    pub const fn phase_increment(&self) -> f32 {
        self.phase_increment
    }

    #[inline]
    pub fn next_sample(&mut self, time: f32) -> f32 {
        // Evaluate all partials from the fundamental phase.
        let sample = self.ribbon.audio_sample(self.phase, time);

        // Advance using the current frequency.
        self.phase += self.phase_increment;

        // Keep phase within the normalised interval.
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

    // NEW: Verify that retuning preserves oscillator phase.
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

    // NEW: Verify frequency-to-phase conversion.
    #[test]
    fn retuning_updates_phase_increment() {
        let mut voice = SpectralVoice::new(48, 48_000.0);

        voice.set_frequency(440.0);

        let expected = 440.0 / 48_000.0;

        assert!((voice.phase_increment() - expected).abs() < 1e-7);
    }

    // NEW: Verify that local detuning survives retuning.
    #[test]
    fn retuning_preserves_detune_ratio() {
        let mut voice = SpectralVoice::detuned(48, 48_000.0, 7.0, 0.0);

        voice.set_frequency(440.0);

        let ratio = 2.0_f32.powf(7.0 / 1200.0);
        let expected = 440.0 * ratio / 48_000.0;

        assert!((voice.phase_increment() - expected).abs() < 1e-7);
    }

    // NEW: Frequency changes must not introduce a phase reset.
    #[test]
    fn retuning_preserves_current_waveform_sample() {
        let mut voice = SpectralVoice::new(48, 48_000.0);

        for _ in 0..100 {
            voice.next_sample(0.0);
        }

        let time = 0.25;

        let before = voice.ribbon.audio_sample(voice.phase(), time);

        voice.set_frequency(880.0);

        let after = voice.ribbon.audio_sample(voice.phase(), time);

        assert_eq!(before, after);
    }

    // NEW: Verify phase advancement after a frequency change.
    #[test]
    fn phase_advances_at_new_frequency() {
        let mut voice = SpectralVoice::from_frequency(100.0, 48_000.0, 0.0, 0.25);

        voice.set_frequency(480.0);

        voice.next_sample(0.0);

        assert!((voice.phase() - 0.26).abs() < 1e-7);
    }

    // NEW: Simulate continuous frequency modulation.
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
