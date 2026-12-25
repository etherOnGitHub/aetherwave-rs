use aetherwave_dsp::{ControlClock, Phase, Ramp};
use std::f64::consts::TAU;

pub struct Texture {
    clock: ControlClock,
    division: u32,
    phases: [Phase; 3],
    increments: [Phase; 3],
    gains: [Ramp; 2],
}

fn texture_gains(phases: [Phase; 3]) -> [f32; 2] {
    let [common, left, right] = phases.map(|p| (p.cycles() * TAU).sin() as f32);
    [left, right].map(|side| 0.8 + common * 0.1 + side * 0.1)
}

impl Texture {
    pub fn new(sample_rate: f32) -> Self {
        let division = (sample_rate / 750.).round().max(1.) as u32;
        Self::with_division(sample_rate, division)
    }

    pub fn with_division(sample_rate: f32, division: u32) -> Self {
        assert!(sample_rate.is_finite() && sample_rate > 0.);
        let phases = [0., 0.33, 0.67].map(Phase::new);
        Self {
            clock: ControlClock::new(division),
            division,
            phases,
            increments: [0.07, 0.11, 0.17]
                .map(|hz| Phase::new(hz * f64::from(division) / f64::from(sample_rate))),
            gains: texture_gains(phases).map(Ramp::new),
        }
    }

    pub fn next_sample(&mut self) -> [f32; 2] {
        if self.clock.tick() {
            // Look ahead one control interval and interpolate to its endpoint.
            for (p, step) in self.phases.iter_mut().zip(self.increments) {
                p.advance(step);
            }
            for (gain, target) in self.gains.iter_mut().zip(texture_gains(self.phases)) {
                gain.set(target, self.division);
            }
        }
        let frame = [self.gains[0].value(), self.gains[1].value()];
        for gain in &mut self.gains {
            gain.advance();
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interpolation_tracks_audio_rate_reference() {
        for rate in [44100., 48000., 96000.] {
            let mut t = Texture::new(rate);
            for i in 0..100000 {
                let time = f64::from(i) / f64::from(rate);
                let expected = texture_gains(
                    [0.07 * time, 0.33 + 0.11 * time, 0.67 + 0.17 * time].map(Phase::new),
                );
                for (a, b) in t.next_sample().into_iter().zip(expected) {
                    assert!((a - b).abs() < 5e-6);
                }
            }
        }
    }
}
