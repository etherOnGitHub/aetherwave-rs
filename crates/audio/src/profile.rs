use crate::envelope::SpectralEnvelope;

pub(crate) const MAX_PARTIALS: usize = 128;
pub(crate) const ACTIVE_ENVELOPE: SpectralEnvelope = SpectralEnvelope::FLAT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AudioPartial {
    pub harmonic: u16,
    pub amplitude: f32,
    pub drift: f64,
    pub phase: f32,
}

impl AudioPartial {
    pub const fn new(harmonic: u16, amplitude: f32, drift: f64, phase: f32) -> Self {
        Self {
            harmonic,
            amplitude,
            drift,
            phase,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FractionalPartial {
    pub ratio: f64,
    pub amplitude: f32,
    pub drift: f64,
    pub phase: f32,
}

impl FractionalPartial {
    pub const fn new(ratio: f64, amplitude: f32, drift: f64, phase: f32) -> Self {
        assert!(ratio.is_finite() && ratio > 0.0);
        assert!(amplitude.is_finite());
        assert!(drift.is_finite());
        assert!(phase.is_finite());

        Self {
            ratio,
            amplitude,
            drift,
            phase,
        }
    }
}

pub(crate) const HOLLOW: [AudioPartial; 4] = [
    AudioPartial::new(5, 0.035, 0.180, 0.00),
    AudioPartial::new(7, 0.020, -0.130, 0.50),
    AudioPartial::new(1, 0.190, 0.045, 0.00),
    AudioPartial::new(3, 0.090, -0.065, 0.50),
];

pub(crate) const ACTIVE_PARTIALS: [AudioPartial; HOLLOW.len()] = HOLLOW;

pub(crate) const PARTIAL_COUNT: usize = ACTIVE_PARTIALS.len();

pub(crate) const FRACTIONAL_PARTIALS: [FractionalPartial; 2] = [
    FractionalPartial::new(std::f64::consts::SQRT_2, 0.025, 0.035, 0.25),
    FractionalPartial::new(2.371, 0.015, -0.045, 0.50),
];

pub(crate) const FRACTIONAL_COUNT: usize = FRACTIONAL_PARTIALS.len();

const _: () = assert!(PARTIAL_COUNT + FRACTIONAL_COUNT <= MAX_PARTIALS);
