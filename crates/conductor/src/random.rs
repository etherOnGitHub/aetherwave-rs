const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
const MIX_A: u64 = 0xBF58_476D_1CE4_E5B9;
const MIX_B: u64 = 0x94D0_49BB_1331_11EB;

#[derive(Debug, Clone)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GAMMA);

        let mut z = self.state;

        z = (z ^ (z >> 30)).wrapping_mul(MIX_A);
        z = (z ^ (z >> 27)).wrapping_mul(MIX_B);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        const SCALE: f64 = 1.0 / ((1_u64 << 53) as f64);
        (bits as f64) * SCALE
    }

    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        let bits = self.next_u64() >> 40;

        const SCALE: f32 = 1.0 / ((1_u32 << 24) as f32);

        (bits as f32) * SCALE
    }

    #[inline]
    pub fn chance(&mut self, probability: f64) -> bool {
        if !(0.0..=1.0).contains(&probability) {
            return false;
        }

        self.next_f64() < probability
    }

    #[inline]
    pub fn range_f64(&mut self, minimum: f64, maximum: f64) -> Option<f64> {
        if !minimum.is_finite() || !maximum.is_finite() || minimum > maximum {
            return None;
        }
        let width = maximum - minimum;

        if !width.is_finite() {
            return None;
        }
        let value = minimum + width * self.next_f64();

        Some(value.clamp(minimum, maximum))
    }
}

#[derive(Debug, Clone)]
pub struct RandomStreams {
    pub harmony: SplitMix64,
    pub timing: SplitMix64,
    pub timbre: SplitMix64,
    pub personality: SplitMix64,
}

impl RandomStreams {
    pub fn new(seed: u64) -> Self {
        const HARMONY: u64 = 1;
        const TIMING: u64 = 2;
        const TIMBRE: u64 = 3;
        const PERSONALITY: u64 = 4;

        let derive = |id: u64| {
            let mut source = SplitMix64::new(seed ^ id);
            SplitMix64::new(source.next_u64())
        };

        Self {
            harmony: derive(HARMONY),
            timing: derive(TIMING),
            timbre: derive(TIMBRE),
            personality: derive(PERSONALITY),
        }
    }
}
