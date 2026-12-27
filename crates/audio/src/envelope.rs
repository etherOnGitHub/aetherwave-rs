#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralEnvelope {
    rolloff: f64,
}

impl SpectralEnvelope {
    pub const FLAT: Self = Self { rolloff: 0.0 };
    pub const BRIGHT: Self = Self { rolloff: 0.5 };
    pub const WARM: Self = Self { rolloff: 1.0 };
    pub const DARK: Self = Self { rolloff: 2.0 };

    pub const fn new(rolloff: f64) -> Option<Self> {
        if !rolloff.is_finite() || rolloff < 0.0 {
            return None;
        }

        Some(Self { rolloff })
    }

    pub const fn rolloff(self) -> f64 {
        self.rolloff
    }

    pub fn gain(self, ratio: f64) -> f32 {
        if !ratio.is_finite() || ratio <= 0.0 {
            return 0.0;
        }

        if ratio <= 1.0 || self.rolloff == 0.0 {
            return 1.0;
        }

        ratio.powf(-self.rolloff) as f32
    }

    pub fn apply(self, ratio: f64, amplitude: f32) -> f32 {
        if !amplitude.is_finite() {
            return 0.0;
        }

        amplitude * self.gain(ratio)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_envelope_preserves_amplitudes() {
        for ratio in [1.0, 1.414, 2.0, 8.0, 128.0] {
            assert_eq!(SpectralEnvelope::FLAT.apply(ratio, 0.25), 0.25,);
        }
    }

    #[test]
    fn fundamental_is_preserved() {
        for envelope in [
            SpectralEnvelope::FLAT,
            SpectralEnvelope::BRIGHT,
            SpectralEnvelope::WARM,
            SpectralEnvelope::DARK,
        ] {
            assert_eq!(envelope.gain(1.0), 1.0);
        }
    }

    #[test]
    fn warm_envelope_halves_amplitude_per_octave() {
        let envelope = SpectralEnvelope::WARM;

        assert_eq!(envelope.gain(2.0), 0.5);
        assert_eq!(envelope.gain(4.0), 0.25);
        assert_eq!(envelope.gain(8.0), 0.125);
    }

    #[test]
    fn dark_envelope_quarters_amplitude_per_octave() {
        let envelope = SpectralEnvelope::DARK;

        assert_eq!(envelope.gain(2.0), 0.25);
        assert_eq!(envelope.gain(4.0), 0.0625);
    }

    #[test]
    fn fractional_ratios_receive_correct_attenuation() {
        let ratio = std::f64::consts::SQRT_2;

        let expected = std::f32::consts::FRAC_1_SQRT_2;

        let actual = SpectralEnvelope::WARM.gain(ratio);

        assert!((actual - expected).abs() < 1e-6);
    }

    #[test]
    fn subharmonics_are_never_amplified() {
        assert_eq!(SpectralEnvelope::DARK.gain(0.5), 1.0);
        assert_eq!(SpectralEnvelope::DARK.gain(0.25), 1.0);
    }

    #[test]
    fn invalid_rolloff_is_rejected() {
        assert!(SpectralEnvelope::new(-1.0).is_none());
        assert!(SpectralEnvelope::new(f64::NAN).is_none());
        assert!(SpectralEnvelope::new(f64::INFINITY).is_none());
    }

    #[test]
    fn invalid_ratios_produce_silence() {
        let envelope = SpectralEnvelope::BRIGHT;

        assert_eq!(envelope.gain(0.0), 0.0);
        assert_eq!(envelope.gain(-1.0), 0.0);
        assert_eq!(envelope.gain(f64::NAN), 0.0);
    }
}
