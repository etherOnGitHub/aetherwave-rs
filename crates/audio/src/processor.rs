use crate::drone::Drone;
use crate::fx::FxBus;
use crate::texture::Texture;
use aetherwave_conductor::{ClockError, Conductor, SplitMix64};
use aetherwave_dsp::OnePole;
use aetherwave_harmony::{
    context::HarmonicContext,
    mode::Mode,
    pitch::PitchClass,
    runtime::{HarmonicRuntime, RuntimeError},
};

#[cfg(any(target_arch = "wasm32", test))]
use crate::telemetry::TelemetryFrame;

const MAX_FRAMES: usize = 2048;
mod ensemble;
const OPENING_MODES: [Mode; 5] = [
    Mode::Ionian,
    Mode::Dorian,
    Mode::Lydian,
    Mode::Mixolydian,
    Mode::Aeolian,
];

pub struct AudioProcessor {
    harmony: HarmonicRuntime,
    drone: Drone,
    ensemble: ensemble::Ensemble,
    texture: Texture,
    fx: FxBus,
    sample_rate: f32,
    sample_position: u64,

    conductor: Option<Conductor>,

    left: [f32; MAX_FRAMES],
    right: [f32; MAX_FRAMES],

    #[cfg(any(target_arch = "wasm32", test))]
    telemetry: TelemetryFrame,

    #[cfg(any(target_arch = "wasm32", test))]
    instrument: [u8; 88],
    gain: OnePole,
    target_gain: f32,
}

#[test]
fn runtime_instrument_dimensions_survive_retuning() {
    use crate::profile::{AudioPartial, FractionalPartial};
    let h = [AudioPartial::new(1, 0.001, 0.02, 0.); 128];
    let f = [FractionalPartial::new(1.5, 0.001, 0.02, 0.); 128];
    let make = |x, y| AudioProcessor::seeded_with_profile(48000., 42, &h[..x], &f[..y]);
    assert!(make(0, 0).is_none());
    assert!(make(127, 2).is_none());
    for (x, y) in [(128, 0), (0, 128), (1, 1), (80, 48)] {
        let mut processor = make(x, y).unwrap();
        processor.set_gain(0.2);
        processor
            .transition_to(HarmonicContext::new(PitchClass::C, Mode::Ionian), 64)
            .unwrap();
        assert!(processor.process(128));
        assert!(processor.left[..128].iter().all(|s| s.is_finite()));
        assert!(processor.left[..128].iter().any(|s| *s != 0.));
        assert_eq!(
            &processor.drone.instrument_frame(&processor.harmony)[2..4],
            &[x as u8, y as u8]
        );
    }
}

impl AudioProcessor {
    pub fn new(sample_rate: f32) -> Self {
        Self::with_context(
            sample_rate,
            HarmonicContext::new(PitchClass::C, Mode::Ionian),
            0,
            crate::voice::Profile::active(sample_rate),
        )
    }

    pub fn seeded(sample_rate: f32, seed: u64) -> Self {
        // Generate once per session, before the worklet starts rendering.
        let (harmonics, fractional) =
            crate::instrument::GeneratedInstrument::seeded(seed).into_playback();
        Self::seeded_with_profile(sample_rate, seed, &harmonics, &fractional)
            .expect("generated instrument and sample rate must be valid")
    }

    /// Prepare a bounded instrument before entering the audio callback.
    pub fn seeded_with_profile(
        sample_rate: f32,
        seed: u64,
        harmonics: &[crate::profile::AudioPartial],
        fractional: &[crate::profile::FractionalPartial],
    ) -> Option<Self> {
        let profile = crate::voice::Profile::prepare(sample_rate, harmonics, fractional)?;
        Some(Self::with_context(
            sample_rate,
            opening_context(seed),
            seed,
            profile,
        ))
    }

    fn with_context(
        sample_rate: f32,
        context: HarmonicContext,
        seed: u64,
        profile: std::sync::Arc<crate::voice::Profile>,
    ) -> Self {
        assert!(
            sample_rate.is_finite() && sample_rate > 0.0,
            "Sample rate must be positive and finite"
        );

        let harmony =
            HarmonicRuntime::new(context).expect("Initial harmonic context must be valid");

        let drone = Drone::prepared(&harmony, sample_rate, seed, profile);

        #[cfg(any(target_arch = "wasm32", test))]
        let telemetry = TelemetryFrame::from(harmony.snapshot());

        Self {
            harmony,
            drone,
            ensemble: ensemble::Ensemble::new(seed, sample_rate),
            texture: Texture::new(sample_rate),
            fx: FxBus::new(sample_rate),
            sample_rate,
            sample_position: 0,

            conductor: None,

            left: [0.0; MAX_FRAMES],
            right: [0.0; MAX_FRAMES],

            #[cfg(any(target_arch = "wasm32", test))]
            telemetry,

            #[cfg(any(target_arch = "wasm32", test))]
            instrument: [0; 88],
            gain: OnePole::new(sample_rate, 0.03),
            target_gain: 0.0,
        }
    }

    pub fn set_gain(&mut self, gain: f32) {
        if gain.is_finite() {
            // Let the existing fade finish, then discard any old tails before resuming.
            if self.target_gain == 0.0 && gain > 0.0 {
                self.ensemble.reset();
            }
            self.target_gain = gain.clamp(0.0, 0.99);
        }
    }

    pub fn transition_to(
        &mut self,
        target: HarmonicContext,
        samples: u32,
    ) -> Result<(), RuntimeError> {
        self.harmony.transition_to(target, samples)?;
        self.drone.transition_voicing(&self.harmony, samples);

        self.stop_conductor();

        Ok(())
    }

    pub fn transition_seconds(
        &mut self,
        target: HarmonicContext,
        seconds: f32,
    ) -> Result<(), RuntimeError> {
        let samples = (f64::from(seconds.max(0.0)) * f64::from(self.sample_rate)).round() as u32;

        self.transition_to(target, samples)
    }

    pub fn next_fifth(&mut self, seconds: f32) -> Result<(), RuntimeError> {
        let target = self.harmony.context().fifth();

        self.transition_seconds(target, seconds)
    }

    pub fn previous_fifth(&mut self, seconds: f32) -> Result<(), RuntimeError> {
        let target = self.harmony.context().fourth();

        self.transition_seconds(target, seconds)
    }

    pub fn set_mode(&mut self, mode: Mode, seconds: f32) -> Result<(), RuntimeError> {
        let target = self.harmony.context().with_mode(mode);

        self.transition_seconds(target, seconds)
    }

    pub fn harmony(&self) -> &HarmonicRuntime {
        &self.harmony
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn capture_telemetry(&mut self) -> *const TelemetryFrame {
        let snapshot = self.harmony.snapshot();

        self.telemetry = TelemetryFrame::from(snapshot);

        std::ptr::from_ref(&self.telemetry)
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn capture_instrument(&mut self) -> *const u8 {
        self.instrument = self.drone.instrument_frame(&self.harmony);
        self.instrument.as_ptr()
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

        let mut start = 0;

        while start < frames {
            if self.conduct().is_err() {
                self.stop_conductor();
            }

            let left = frames - start;
            let count = self
                .conductor
                .as_ref()
                .and_then(|conductor| conductor.clock().remaining_samples(self.sample_position))
                .map_or(left, |remaining| remaining.clamp(1, left as u64) as usize);
            self.render_span(start, start + count);

            start += count;
        }
        true
    }

    fn render_span(&mut self, start: usize, end: usize) {
        for i in start..end {
            let gain = self.gain.update(self.target_gain);
            let [left, right] = self.drone.render(&self.harmony);

            let [texture_l, texture_r] = self.texture.next_sample();

            let input = [left * texture_l, right * texture_r];

            let [processed_l, processed_r] = self.fx.process(input);

            // Keep the drone's processing independent, sharing only the master fade.
            let [l, r] = self.ensemble.sample(&self.harmony);
            self.left[i] = (processed_l + l) * gain;
            self.right[i] = (processed_r + r) * gain;

            self.harmony.advance();

            self.sample_position = self.sample_position.wrapping_add(1);
        }
    }

    pub fn start_conductor(&mut self, seed: u64) -> Result<(), ClockError> {
        self.conductor = Some(Conductor::new(
            self.sample_rate,
            self.sample_position,
            seed,
            self.harmony.context(),
        )?);

        Ok(())
    }

    pub fn stop_conductor(&mut self) {
        self.conductor = None;
    }

    pub fn conductor(&self) -> Option<&Conductor> {
        self.conductor.as_ref()
    }

    fn conduct(&mut self) -> Result<(), ClockError> {
        let Some(conductor) = self.conductor.as_mut() else {
            return Ok(());
        };

        let now = self.sample_position;

        if let Some(decision) = conductor.poll(now, self.harmony.context())? {
            let samples = (decision.glide_seconds * f64::from(self.sample_rate)).round() as u32;

            let destination = decision.selection.candidate.context;

            if self.harmony.transition_to(destination, samples).is_ok() {
                self.drone.transition_voicing(&self.harmony, samples);
                conductor.accept(now)?;
            } else {
                conductor.reject(now)?;
            }
        }
        Ok(())
    }
}

fn opening_context(seed: u64) -> HarmonicContext {
    let mut rng = SplitMix64::new(seed ^ 0xA37E_2026);
    let root = (rng.next_u64() % 12) as u8;
    let mode = (rng.next_u64() % OPENING_MODES.len() as u64) as usize;
    HarmonicContext::new(PitchClass::from_index(root), OPENING_MODES[mode])
}

// Keep the conductor's sample-boundary checks separate from DSP unit tests.
#[cfg(test)]
mod conductor_tests;

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: f32 = 48_000.0;

    #[test]
    fn interrupted_render_is_independent_of_block_boundaries() {
        fn render(block: usize) -> Vec<[f32; 2]> {
            let mut p = AudioProcessor::new(SAMPLE_RATE);
            p.set_gain(0.1);
            let mut output = Vec::new();
            for (forward, frames) in [(true, 255), (false, 1027)] {
                if forward {
                    p.next_fifth(0.01).unwrap();
                } else {
                    p.previous_fifth(0.01).unwrap();
                }
                for offset in (0..frames).step_by(block) {
                    let n = block.min(frames - offset);
                    assert!(p.process(n));
                    output.extend((0..n).map(|i| [p.left[i], p.right[i]]));
                }
            }
            output
        }
        let single = render(1);
        for block in [63, 128, 257, 2048] {
            assert_eq!(single, render(block));
        }
    }

    #[test]
    fn drone_output_is_finite_and_bounded() {
        let mut processor = AudioProcessor::new(SAMPLE_RATE);

        processor.set_gain(0.2);

        assert!(processor.process(2048));

        for i in 0..2048 {
            assert!(processor.left[i].is_finite());
            assert!(processor.right[i].is_finite());

            assert!(processor.left[i].abs() <= 1.0);
            assert!(processor.right[i].abs() <= 1.0);
        }

        // Ensure we are actually generating audio.
        assert!(processor.left.iter().any(|&sample| sample != 0.0));
    }

    #[test]
    fn harmony_advances_once_per_audio_sample() {
        let mut processor = AudioProcessor::new(SAMPLE_RATE);

        let target = HarmonicContext::new(PitchClass::D, Mode::Ionian);

        processor.transition_to(target, 100).unwrap();

        assert!(processor.process(99));

        assert!(processor.harmony().is_transitioning());

        assert!(processor.process(1));

        assert!(!processor.harmony().is_transitioning());

        assert_eq!(processor.harmony().settled_context(), target);
    }

    #[test]
    fn fifth_navigation_updates_context() {
        let mut processor = AudioProcessor::new(SAMPLE_RATE);

        processor.next_fifth(0.0).unwrap();

        assert_eq!(
            processor.harmony().context(),
            HarmonicContext::new(PitchClass::G, Mode::Ionian,)
        );

        processor.previous_fifth(0.0).unwrap();

        assert_eq!(
            processor.harmony().context(),
            HarmonicContext::new(PitchClass::C, Mode::Ionian,)
        );
    }

    #[test]
    fn mode_changes_preserve_tonal_centre() {
        let mut processor = AudioProcessor::new(SAMPLE_RATE);

        processor.set_mode(Mode::Dorian, 0.0).unwrap();

        assert_eq!(
            processor.harmony().context(),
            HarmonicContext::new(PitchClass::C, Mode::Dorian,)
        );
    }

    #[test]
    fn audio_remains_finite_during_transition() {
        let mut processor = AudioProcessor::new(SAMPLE_RATE);

        processor.set_gain(0.2);

        let target = HarmonicContext::new(PitchClass::D, Mode::Ionian);

        processor.transition_to(target, 4096).unwrap();

        for _ in 0..2 {
            assert!(processor.process(2048));

            for i in 0..2048 {
                assert!(processor.left[i].is_finite());
                assert!(processor.right[i].is_finite());
            }
        }

        assert!(!processor.harmony().is_transitioning());
    }

    #[test]
    fn oversized_buffer_is_rejected() {
        let mut processor = AudioProcessor::new(SAMPLE_RATE);

        assert!(!processor.process(MAX_FRAMES + 1));

        assert_eq!(processor.sample_position, 0);
    }

    #[test]
    fn seconds_convert_to_sample_duration() {
        let mut processor = AudioProcessor::new(SAMPLE_RATE);

        processor.next_fifth(0.01).unwrap();

        assert!(processor.process(479));
        assert!(processor.harmony().is_transitioning());

        assert!(processor.process(1));
        assert!(!processor.harmony().is_transitioning());
    }
}
