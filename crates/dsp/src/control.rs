/// Advance once per frame, across block boundaries. Tick zero is immediate.
pub struct ControlClock {
    division: u32,
    remaining: u32,
}

impl ControlClock {
    pub fn new(division: u32) -> Self {
        assert!(division > 0);
        Self {
            division,
            remaining: 0,
        }
    }

    pub fn tick(&mut self) -> bool {
        if self.remaining == 0 {
            self.remaining = self.division - 1;
            true
        } else {
            self.remaining -= 1;
            false
        }
    }
}

/// Linear interpolation with an exact endpoint and interruptible targets.
#[derive(Clone, Copy, Default)]
pub struct Ramp {
    current: f32,
    target: f32,
    delta: f32,
    remaining: u32,
}

impl Ramp {
    pub fn new(value: f32) -> Self {
        Self {
            current: value,
            target: value,
            ..Self::default()
        }
    }

    pub fn set(&mut self, target: f32, frames: u32) {
        if frames == 0 {
            *self = Self::new(target);
        } else {
            self.target = target;
            self.remaining = frames;
            self.delta = (target - self.current) / frames as f32;
        }
    }

    pub fn value(&self) -> f32 {
        self.current
    }
    pub fn settled(&self) -> bool {
        self.remaining == 0
    }

    pub fn advance(&mut self) {
        if self.remaining > 0 {
            self.remaining -= 1;
            self.current = if self.remaining == 0 {
                self.target
            } else {
                self.current + self.delta
            };
        }
    }
}

/// Exponential smoothing. After one time constant the residual is 1/e.
pub struct OnePole {
    coefficient: f32,
    value: f32,
}

impl OnePole {
    pub fn new(rate: f32, seconds: f32) -> Self {
        assert!(rate.is_finite() && rate > 0. && seconds.is_finite() && seconds > 0.);
        Self {
            coefficient: -(-1.0 / (rate * seconds)).exp_m1(),
            value: 0.,
        }
    }
    pub fn update(&mut self, target: f32) -> f32 {
        self.value += (target - self.value) * self.coefficient;
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn control_ticks_cross_uneven_blocks() {
        for block in [1, 17, 64, 127, 512] {
            let mut clock = ControlClock::new(63);
            for i in 0..10 {
                for j in 0..block {
                    assert_eq!(clock.tick(), (i * block + j) % 63 == 0);
                }
            }
        }
    }
    #[test]
    fn ramps_restart_from_current_value() {
        let mut r = Ramp::new(1.);
        r.set(0., 4);
        r.advance();
        assert_eq!(r.value(), 0.75);
        r.set(0.25, 2);
        r.advance();
        assert_eq!(r.value(), 0.5);
        r.advance();
        assert!(r.settled());
        assert_eq!(r.value(), 0.25);
    }
    #[test]
    fn time_constant_tracks_rate() {
        for rate in [44100, 48000, 96000] {
            let mut s = OnePole::new(rate as f32, 0.03);
            for _ in 0..rate * 3 / 100 {
                s.update(1.);
            }
            assert!((s.value - (1. - (-1f32).exp())).abs() < 2e-6);
        }
    }
}
