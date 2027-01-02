mod delay;
mod low_pass;
mod reverb;
use low_pass::StereoLowPass;

pub(crate) use crate::fx::reverb::StereoReverb;

const LOW_PASS_HZ: f32 = 17_000.0;
const REVERB_MIX: f32 = 0.33;

pub(crate) struct FxBus {
    low_pass: StereoLowPass,
    reverb: StereoReverb,
}

impl FxBus {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            low_pass: StereoLowPass::new(sample_rate, LOW_PASS_HZ),
            reverb: StereoReverb::new(sample_rate),
        }
    }

    #[inline]
    pub fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        let dry = self.low_pass.process(input);
        let wet = self.reverb.process(dry);

        [
            dry[0] + (wet[0] - dry[0]) * REVERB_MIX,
            dry[1] + (wet[1] - dry[1]) * REVERB_MIX,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_preserves_silence() {
        let mut bus = StereoLowPass::new(48_000.0, LOW_PASS_HZ);

        for _ in 0..4096 {
            assert_eq!(bus.process([0.0, 0.0]), [0.0, 0.0]);
        }
    }

    #[test]
    fn filter_preserves_channel_independence() {
        let mut bus = StereoLowPass::new(48_000.0, LOW_PASS_HZ);

        for _ in 0..4096 {
            let output = bus.process([1.0, 0.0]);

            assert_eq!(output[1], 0.0);
        }
    }

    #[test]
    fn filter_converges_to_unity_dc_gain() {
        let mut bus = StereoLowPass::new(48_000.0, LOW_PASS_HZ);

        let mut output = [0.0; 2];

        for _ in 0..4096 {
            output = bus.process([1.0, 1.0]);
        }

        for sample in output {
            assert!((sample - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn filter_attenuates_nyquist_frequency() {
        let mut bus = StereoLowPass::new(48_000.0, LOW_PASS_HZ);

        let mut output = [0.0; 2];

        for i in 0..4096 {
            let input = if i % 2 == 0 { 1.0 } else { -1.0 };

            output = bus.process([input, input]);
        }

        for sample in output {
            assert!(sample.abs() < 1e-5);
        }
    }
}
