use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy)]
pub struct Oscillator {
    pub frequency: f32,
    pub speed: f32,
    pub amplitude: f32,
}

impl Oscillator {
    #[inline]
    pub fn sample(&self, x: f32, time: f32) -> f32 {
        (x * self.frequency + time * self.speed).sin() * self.amplitude
    }

    #[inline]
    pub fn periodic_sample(&self, phase: f32, time: f32, harmonic: u32) -> f32 {
        let angle = phase * TAU * harmonic as f32 + time * self.speed;
        angle.sin() * self.amplitude
    }
}
