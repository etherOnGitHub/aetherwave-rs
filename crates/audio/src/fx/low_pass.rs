use std::f64::consts::{FRAC_1_SQRT_2, TAU};

#[derive(Debug, Clone, Copy)]
struct Coefficients {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct FilterState {
    z1: f32,
    z2: f32,
}

pub(super) struct StereoLowPass {
    coefficients: Coefficients,
    states: [FilterState; 2],
}

impl Coefficients {
    fn low_pass(sample_rate: f32, cutoff: f32) -> Self {
        assert!(sample_rate.is_finite() && sample_rate > 0.0);
        assert!(cutoff.is_finite() && cutoff > 0.0);

        let sample_rate = f64::from(sample_rate);

        let cutoff = f64::from(cutoff).min(sample_rate * 0.475);

        let q = FRAC_1_SQRT_2;

        let omega = TAU * cutoff / sample_rate;

        let (sin, cos) = omega.sin_cos();

        let alpha = sin / (2.0 * q);

        let inverse_a0 = 1.0 / (1.0 + alpha);

        let b0 = (1.0 - cos) * 0.5 * inverse_a0;

        Self {
            b0: b0 as f32,
            b1: (2.0 * b0) as f32,
            b2: b0 as f32,
            a1: (-2.0 * cos * inverse_a0) as f32,
            a2: ((1.0 - alpha) * inverse_a0) as f32,
        }
    }
}

impl FilterState {
    #[inline]
    fn process(&mut self, input: f32, c: Coefficients) -> f32 {
        let output = c.b0 * input + self.z1;

        self.z1 = c.b1 * input - c.a1 * output + self.z2;

        self.z2 = c.b2 * input - c.a2 * output;

        output
    }
}

impl StereoLowPass {
    pub(super) fn new(sample_rate: f32, cutoff: f32) -> Self {
        Self {
            coefficients: Coefficients::low_pass(sample_rate, cutoff),

            states: [FilterState::default(); 2],
        }
    }

    #[inline]
    pub(super) fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        [
            self.states[0].process(input[0], self.coefficients),
            self.states[1].process(input[1], self.coefficients),
        ]
    }
}
