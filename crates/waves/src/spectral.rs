use crate::oscillator::Oscillator;

#[derive(Debug, Clone, Copy)]
pub struct SpectralRibbon {
    pub master_primary: Oscillator,
    pub master_secondary: Oscillator,
    pub internal_a: Oscillator,
    pub internal_b: Oscillator,

    pub master_amplitude: f32,
    pub internal_amplitude: f32,
}

impl Default for SpectralRibbon {
    fn default() -> Self {
        Self {
            master_primary: Oscillator {
                frequency: 1.5,
                speed: 0.4,
                amplitude: 0.7,
            },
            master_secondary: Oscillator {
                frequency: 0.5,
                speed: -0.15,
                amplitude: 0.3,
            },
            internal_a: Oscillator {
                frequency: 3.0,
                speed: 0.125,
                amplitude: 0.6,
            },
            internal_b: Oscillator {
                frequency: 5.0,
                speed: -0.0875,
                amplitude: 0.2,
            },
            master_amplitude: 0.15,
            internal_amplitude: 0.65,
        }
    }
}

impl SpectralRibbon {
    pub fn master_wave(&self, x: f32, time: f32) -> f32 {
        (self.master_primary.sample(x, time) + self.master_secondary.sample(x, time))
            * self.master_amplitude
    }
    pub fn audio_sample(&self, phase: f32, time: f32) -> f32 {
        let primary = self.master_primary.periodic_sample(phase, time, 3);

        let secondary = self.master_secondary.periodic_sample(phase, time, 1);

        let internal_a = self.internal_a.periodic_sample(phase, time, 6);

        let internal_b = self.internal_b.periodic_sample(phase, time, 10);

        let master = (primary + secondary) * self.master_amplitude;
        let internal = (internal_a + internal_b) * self.internal_amplitude;

        (master + internal) * 0.5
    }
}
