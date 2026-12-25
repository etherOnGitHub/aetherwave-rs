use crate::texture::Texture;
use crate::unison::UnisonVoice;

const MAX_FRAMES: usize = 2048;

pub struct AudioProcessor {
    voice: UnisonVoice,
    texture: Texture,
    sample_rate: f32,
    sample_position: u64,

    left: [f32; MAX_FRAMES],
    right: [f32; MAX_FRAMES],

    gain: f32,
    target_gain: f32,
    smoothing: f32,
}

impl AudioProcessor {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            voice: UnisonVoice::new(48, sample_rate),
            texture: Texture::new(sample_rate),

            sample_rate,
            sample_position: 0,

            left: [0.0; MAX_FRAMES],
            right: [0.0; MAX_FRAMES],

            gain: 0.0,
            target_gain: 0.0,

            smoothing: 1.0 - (-1.0 / (sample_rate * 0.03)).exp(),
        }
    }

    pub fn set_gain(&mut self, gain: f32) {
        if gain.is_finite() {
            self.target_gain = gain.clamp(0.0, 0.2);
        }
    }

    pub fn output_ptr(&self, channel: u32) -> *const f32 {
        match channel {
            0 => self.left.as_ptr(),
            1 => self.right.as_ptr(),
            _ => std::ptr::null(),
        }
    }

    pub fn process(&mut self, frames: usize) -> bool {
        if frames > MAX_FRAMES {
            return false;
        }

        for i in 0..frames {
            let time = (self.sample_position as f64 / self.sample_rate as f64) as f32;

            self.gain += (self.target_gain - self.gain) * self.smoothing;

            let [left, right] = self.voice.next_sample(time);

            let [texture_l, texture_r] = self.texture.next_sample();

            self.left[i] = left * texture_l * self.gain;
            self.right[i] = right * texture_r * self.gain;

            self.sample_position += 1;
        }

        true
    }
}
