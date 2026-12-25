use std::f32::consts::TAU;

pub struct Texture {
    phases: [f32; 3],
    increments: [f32; 3],
}

impl Texture {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            phases: [0.0, 0.33, 0.67],

            increments: [0.07 / sample_rate, 0.11 / sample_rate, 0.17 / sample_rate],
        }
    }

    pub fn next_sample(&mut self) -> [f32; 2] {
        let common = (self.phases[0] * TAU).sin();

        let left = (self.phases[1] * TAU).sin();
        let right = (self.phases[2] * TAU).sin();

        for i in 0..3 {
            self.phases[i] += self.increments[i];
            self.phases[i] -= self.phases[i].floor();
        }

        [
            0.8 + common * 0.1 + left * 0.1,
            0.8 + common * 0.1 + right * 0.1,
        ]
    }
}
