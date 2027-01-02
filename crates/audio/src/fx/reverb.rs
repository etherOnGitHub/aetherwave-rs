use super::delay::DelayLine;
use aetherwave_dsp::{Phase, Table, shared_sine};
use std::f64::consts::TAU;

const DELAY_TIMES: [f32; 8] = [
    0.0411, 0.0533, 0.0677, 0.0839, 0.0999, 0.1050, 0.1167, 0.1299,
];

const PRE_DELAY: f32 = 0.015;
const DECAY_SECONDS: f32 = 12.0;
const DAMPING_HZ: f32 = 8_000.0;

// Different all-pass lengths spread the first reflections across the stereo field.
const DIFFUSION: [[f32; 4]; 2] = [
    [0.0031, 0.0047, 0.0079, 0.0127],
    [0.0037, 0.0053, 0.0089, 0.0139],
];
const RATES_HZ: [f64; 8] = [0.071, 0.109, 0.083, 0.137, 0.157, 0.097, 0.173, 0.127];
const DEPTH_SECONDS: f32 = 0.00045;

#[inline]
fn diffuse(mut x: f32, stages: &mut [DelayLine; 4]) -> f32 {
    const G: f32 = 0.65;
    for stage in stages {
        let y = stage.read() - G * x;
        stage.write(x + G * y);
        x = y;
    }
    x
}

pub(crate) struct StereoReverb {
    // Independent stereo pre-delay.
    pre_delay: [DelayLine; 2],

    diffusers: [[DelayLine; 4]; 2],

    // Eight moving read heads share the synth's sine table.
    sine: &'static Table<4096>,
    phases: [Phase; 8],
    steps: [Phase; 8],
    depth: f32,
    delays: [DelayLine; 8],

    // Individual feedback coefficients.
    feedback: [f32; 8],

    // Persistent damping filter states.
    damping: [f32; 8],

    // Shared damping coefficient.
    damping_alpha: f32,
}

#[inline]
fn hadamard(input: [f32; 8]) -> [f32; 8] {
    // Three butterfly stages, normalised by 1/sqrt(8) to preserve energy.
    let mut x = input;
    for stride in [1, 2, 4] {
        for group in x.chunks_exact_mut(2 * stride) {
            let (lo, hi) = group.split_at_mut(stride);
            for (a, b) in lo.iter_mut().zip(hi) {
                (*a, *b) = (*a + *b, *a - *b);
            }
        }
    }
    x.map(|v| v * (0.5 * std::f32::consts::FRAC_1_SQRT_2))
}

impl StereoReverb {
    pub(super) fn new(sample_rate: f32) -> Self {
        Self::with_decay(sample_rate, DECAY_SECONDS)
    }

    // Keep interaction reflections out of the drone's long feedback network.
    pub(crate) fn clear(&mut self) {
        for line in self
            .pre_delay
            .iter_mut()
            .chain(self.diffusers.iter_mut().flatten())
            .chain(&mut self.delays)
        {
            line.clear();
        }
        self.damping.fill(0.);
    }

    pub(crate) fn with_decay(sample_rate: f32, seconds_to_decay: f32) -> Self {
        assert!(sample_rate.is_finite() && sample_rate > 0.0);

        // Convert durations into whole sample counts.
        let samples = |seconds: f32| (seconds * sample_rate).round().max(1.0) as usize;

        // Allocate the stereo pre-delay buffers.
        let pre_delay = std::array::from_fn(|_| DelayLine::new(samples(PRE_DELAY)));

        // Calculate the actual delay lengths.
        let lengths = DELAY_TIMES.map(samples);

        // Allocate the feedback delay network.
        // Extra samples allow the tap to travel either side of the nominal delay.
        let depth = (DEPTH_SECONDS * sample_rate)
            .round()
            .min((lengths[0] - 1) as f32);
        let delays = lengths.map(|n| DelayLine::new(n + depth as usize));

        // Calculate independent RT60 feedback coefficients.
        let feedback = lengths.map(|length| {
            let seconds = length as f64 / f64::from(sample_rate);

            10.0_f64.powf(-3.0 * seconds / f64::from(seconds_to_decay)) as f32
        });

        // Calculate a one-pole damping filter coefficient.
        let cutoff = DAMPING_HZ.min(sample_rate * 0.475);

        let omega = TAU * f64::from(cutoff) / f64::from(sample_rate);

        let damping_alpha = (1.0 - (-omega).exp()) as f32;

        Self {
            pre_delay,
            diffusers: DIFFUSION.map(|times| times.map(|t| DelayLine::new(samples(t)))),
            sine: shared_sine(),
            phases: std::array::from_fn(|i| Phase::new(i as f64 / 8.0)),
            steps: RATES_HZ.map(|hz| Phase::new(hz / f64::from(sample_rate))),
            depth,
            delays,
            feedback,
            damping: [0.0; 8],
            damping_alpha,
        }
    }

    #[inline]
    pub(crate) fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        // Delay the incoming stereo signal.
        let left = self.pre_delay[0].process(input[0]);
        let right = self.pre_delay[1].process(input[1]);

        let l = diffuse(left, &mut self.diffusers[0]) * 0.5;
        let r = diffuse(right, &mut self.diffusers[1]) * 0.5;
        let injection = [l, r, -l, r, l, -r, l, r];

        // Read all taps before writing feedback. Slow modulation breaks up static resonances.
        let delayed = std::array::from_fn(|i| {
            let offset = self.depth * (1.0 + self.sine.lookup(self.phases[i]));
            self.phases[i].advance(self.steps[i]);
            self.delays[i].read_offset(offset)
        });
        let mixed = hadamard(delayed);

        for i in 0..8 {
            // Gradually absorb high-frequency energy.
            self.damping[i] += self.damping_alpha * (mixed[i] - self.damping[i]);

            // Apply the delay-specific decay coefficient.
            let feedback = self.damping[i] * self.feedback[i];

            // Combine new input and existing reflections.
            self.delays[i].write(injection[i] + feedback);
        }

        // Extract decorrelated stereo reflections.
        [
            (delayed[0] + delayed[2] - delayed[5] + delayed[7]) * 0.5,
            (delayed[1] - delayed[3] + delayed[4] + delayed[6]) * 0.5,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hadamard_preserves_energy() {
        let input = [0.8, -0.4, 0.2, 0.6, 0.1, 0.9, -0.3, 0.5];

        let output = hadamard(input);

        let energy = |values: [f32; 8]| values.iter().map(|x| x * x).sum::<f32>();

        assert!((energy(input) - energy(output)).abs() < 1e-6);
    }

    #[test]
    fn every_line_reaches_every_other_line() {
        for i in 0..8 {
            let mut impulse = [0.; 8];
            impulse[i] = 1.;
            let mixed = hadamard(impulse);
            assert!(mixed.iter().all(|v| (v * v - 0.125).abs() < 1e-6));
            for (a, b) in hadamard(mixed).into_iter().zip(impulse) {
                assert!((a - b).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn reverb_preserves_silence() {
        let mut reverb = StereoReverb::new(48_000.0);

        for _ in 0..48_000 {
            assert_eq!(reverb.process([0.0, 0.0]), [0.0, 0.0]);
        }
    }

    #[test]
    fn reverb_respects_pre_delay() {
        let mut reverb = StereoReverb::new(48_000.0);

        for i in 0..(48_000.0 * PRE_DELAY).round() as usize {
            let input = if i == 0 { [1.0, 1.0] } else { [0.0, 0.0] };

            assert_eq!(reverb.process(input), [0.0, 0.0]);
        }
    }

    #[test]
    fn impulse_produces_stable_decaying_tail() {
        let mut reverb = StereoReverb::new(48_000.0);

        let mut early_energy = 0.0;
        let mut late_energy = 0.0;

        for i in 0..432_000 {
            let input = if i == 0 { [1.0, 1.0] } else { [0.0, 0.0] };

            let [left, right] = reverb.process(input);

            assert!(left.is_finite());
            assert!(right.is_finite());

            let energy = left * left + right * right;

            if i < 48_000 {
                early_energy += energy;
            }

            if i >= 384_000 {
                late_energy += energy;
            }
        }

        assert!(early_energy > 0.0);
        assert!(late_energy > 0.0 && late_energy < early_energy * 0.0001);
    }
}
