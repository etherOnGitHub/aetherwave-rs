pub const PARTIAL_COUNT: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralPartial {
    pub harmonic: u16,
    pub amplitude: f32,
    pub drift: f64,
    pub phase: f32,
}

impl SpectralPartial {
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
pub struct SpectralProfile {
    pub partials: [SpectralPartial; PARTIAL_COUNT],
}

impl SpectralProfile {
    pub const RIBBON: Self = Self {
        partials: [
            SpectralPartial::new(3, 0.0525, 0.4000, 0.0),
            SpectralPartial::new(1, 0.0225, -0.1500, 0.0),
            SpectralPartial::new(6, 0.1950, 0.1250, 0.0),
            SpectralPartial::new(10, 0.0650, -0.0875, 0.0),
        ],
    };

    pub const VELVET: Self = Self {
        partials: [
            SpectralPartial::new(3, 0.025, 0.070, 0.25),
            SpectralPartial::new(4, 0.010, -0.030, 0.50),
            SpectralPartial::new(1, 0.230, 0.015, 0.00),
            SpectralPartial::new(2, 0.070, -0.025, 0.12),
        ],
    };

    pub const GLASS: Self = Self {
        partials: [
            SpectralPartial::new(3, 0.035, 0.650, 0.10),
            SpectralPartial::new(1, 0.025, -0.200, 0.00),
            SpectralPartial::new(9, 0.165, 0.350, 0.25),
            SpectralPartial::new(15, 0.110, -0.270, 0.75),
        ],
    };

    pub const HOLLOW: Self = Self {
        partials: [
            SpectralPartial::new(5, 0.035, 0.180, 0.00),
            SpectralPartial::new(7, 0.020, -0.130, 0.50),
            SpectralPartial::new(1, 0.190, 0.045, 0.00),
            SpectralPartial::new(3, 0.090, -0.065, 0.50),
        ],
    };

    pub const EMBER: Self = Self {
        partials: [
            SpectralPartial::new(2, 0.040, 0.320, 0.25),
            SpectralPartial::new(3, 0.035, -0.410, 0.75),
            SpectralPartial::new(4, 0.150, 0.190, 0.12),
            SpectralPartial::new(7, 0.110, -0.230, 0.63),
        ],
    };
}

pub const SOUND_BANK: [SpectralProfile; 5] = [
    SpectralProfile::RIBBON,
    SpectralProfile::VELVET,
    SpectralProfile::GLASS,
    SpectralProfile::HOLLOW,
    SpectralProfile::EMBER,
];

pub const ACTIVE_PROFILE: SpectralProfile = SOUND_BANK[3];
