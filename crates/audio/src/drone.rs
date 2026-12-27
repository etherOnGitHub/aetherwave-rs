use aetherwave_harmony::{
    register::RegisterPolicy,
    registry::{LANE_COUNT, PitchId},
    runtime::HarmonicRuntime,
    voicing::{Voicing, solve_voicing, solve_voicing_from},
};

use crate::{
    VoicePool,
    octave::OctaveTrajectory,
    polyphony::Polyphony,
    unison::UnisonVoice,
    voice::{Profile, at_time},
};

const OCTAVE_OFFSETS: [i8; LANE_COUNT] = [-2, 0, -1, 0, -2, 0, -1];

pub struct DroneVoice {
    pitch_id: PitchId,
    voice: UnisonVoice,
    octave: OctaveTrajectory,
    gain: f32,
    last_frequency: f32,
}

impl DroneVoice {
    pub fn follow(
        harmony: &HarmonicRuntime,
        pitch_id: PitchId,
        sample_rate: f32,
        octave_offset: i8,
        gain: f32,
    ) -> Self {
        Self::new(
            pitch_id,
            harmony.frequency(pitch_id) as f32,
            sample_rate,
            octave_offset,
            gain,
        )
    }

    pub fn new(
        pitch_id: PitchId,
        frequency: f32,
        sample_rate: f32,
        octave_offset: i8,
        gain: f32,
    ) -> Self {
        let octave = OctaveTrajectory::new(octave_offset);
        let frequency = frequency * octave.current() as f32;

        Self {
            pitch_id,
            voice: UnisonVoice::from_frequency(frequency, sample_rate),
            octave,
            gain,
            last_frequency: frequency,
        }
    }

    #[inline]
    fn synchronise(&mut self, harmony: &HarmonicRuntime) {
        let harmonic_hz = harmony.frequency(self.pitch_id);
        let frequency = (harmonic_hz * self.octave.current()) as f32;
        if frequency != self.last_frequency {
            self.voice.set_frequency(frequency);
            self.last_frequency = frequency;
        }
    }

    #[inline]
    pub fn next_sample(&mut self, harmony: &HarmonicRuntime, time: f32) -> [f32; 2] {
        self.render(harmony, &at_time(time))
    }

    #[inline]
    fn render(
        &mut self,
        harmony: &HarmonicRuntime,
        motion: &[aetherwave_dsp::Modulation],
    ) -> [f32; 2] {
        self.synchronise(harmony);

        let [left, right] = self.voice.render(motion);

        self.octave.advance();

        [left * self.gain, right * self.gain]
    }
}

pub struct Drone {
    voices: VoicePool<DroneVoice, LANE_COUNT>,
    motion: Box<[aetherwave_dsp::Modulation]>,
    #[cfg(any(target_arch = "wasm32", test))]
    fractional_count: u8,

    polyphony: Polyphony,
    pitch_ids: [PitchId; LANE_COUNT],
    voicing: Voicing,
}

impl Drone {
    // A separate versioned frame keeps the harmony ABI unchanged.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn instrument_frame(&mut self, harmony: &HarmonicRuntime) -> [u8; 88] {
        let mut frame = [0; 88];
        frame[..4].copy_from_slice(&[1, 0, self.motion.len() as u8, self.fractional_count]);
        self.voices.for_each_active_mut(|v| {
            let i = v.pitch_id.index();
            frame[1] |= 1 << i;
            let start = 4 + 12 * i;
            for (bytes, value) in frame[start..start + 12]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip([
                    (harmony.frequency(v.pitch_id) * v.octave.current()) as f32,
                    v.octave.current().log2() as f32,
                    v.gain,
                ])
            {
                bytes.copy_from_slice(&value.to_le_bytes());
            }
        });
        frame
    }

    pub fn new(harmony: &HarmonicRuntime, sample_rate: f32) -> Self {
        Self::seeded(harmony, sample_rate, 0)
    }

    pub fn seeded(harmony: &HarmonicRuntime, sample_rate: f32, seed: u64) -> Self {
        Self::prepared(harmony, sample_rate, seed, Profile::active(sample_rate))
    }

    pub(crate) fn prepared(
        harmony: &HarmonicRuntime,
        sample_rate: f32,
        seed: u64,
        profile: std::sync::Arc<Profile>,
    ) -> Self {
        const WEIGHTS: [f32; LANE_COUNT] = [1.0, 0.10, 0.55, 0.15, 0.80, 0.20, 0.25];

        let polyphony = Polyphony::seeded(seed);

        let total_weight: f32 = WEIGHTS
            .iter()
            .enumerate()
            .filter(|(i, _)| polyphony.is_active(*i))
            .map(|(_, weight)| *weight)
            .sum();

        let context = harmony.context();

        let mut degrees = [context.root; LANE_COUNT];

        let mut index = 0;

        for semitone in 0..12u8 {
            let pitch = context.root.transpose(semitone);

            if context.scale().contains(pitch) {
                degrees[index] = pitch;
                index += 1;
            }
        }
        let pitch_ids = degrees.map(|pitch| {
            harmony
                .resolve(pitch)
                .expect("Scale degree must have pitch lane")
        });

        let frequencies: [f64; LANE_COUNT] = std::array::from_fn(|i| {
            let base = harmony.frequency(pitch_ids[i]);
            let ratio = 2.0_f64.powi(i32::from(OCTAVE_OFFSETS[i]));

            base * ratio
        });
        let voicing = solve_voicing(&frequencies, &RegisterPolicy::DRONE, polyphony.mask());
        let adjustments = voicing.offsets();

        let mut voices = VoicePool::default();

        for i in 0..LANE_COUNT {
            if !polyphony.is_active(i) {
                continue;
            }

            let octave_offset = OCTAVE_OFFSETS[i] + adjustments[i];

            let gain = WEIGHTS[i] / total_weight;

            let pitch_id = pitch_ids[i];
            let octave = OctaveTrajectory::new(octave_offset);
            let last_frequency = harmony.frequency(pitch_id) as f32 * octave.current() as f32;
            let voice = DroneVoice {
                pitch_id,
                octave,
                gain,
                last_frequency,
                voice: UnisonVoice::prepared(last_frequency, sample_rate, &profile),
            };

            voices.start(voice, 0).expect("One slot per active lane");
        }
        Self {
            voices,
            motion: profile.motion.clone(),
            #[cfg(any(target_arch = "wasm32", test))]
            fractional_count: profile.fractional.len() as u8,
            polyphony,
            pitch_ids,
            voicing,
        }
    }

    fn destination_frequencies(&self, harmony: &HarmonicRuntime) -> [f64; LANE_COUNT] {
        std::array::from_fn(|i| {
            let id = self.pitch_ids[i];
            let target = harmony.target_frequency(id);
            let ratio = 2.0_f64.powi(i32::from(OCTAVE_OFFSETS[i]));

            target * ratio
        })
    }

    pub fn plan_voicing(&self, harmony: &HarmonicRuntime) -> Voicing {
        let frequencies = self.destination_frequencies(harmony);

        solve_voicing_from(
            &frequencies,
            &RegisterPolicy::DRONE,
            self.polyphony.mask(),
            Some(self.voicing),
        )
    }

    pub fn transition_voicing(&mut self, harmony: &HarmonicRuntime, samples: u32) {
        let destination = self.plan_voicing(harmony);
        let adjustments = destination.offsets();
        let pitch_ids = &self.pitch_ids;

        self.voices.for_each_active_mut(|voice| {
            let degree = pitch_ids
                .iter()
                .position(|&id| id == voice.pitch_id)
                .expect("Drone voice must have a harmonic lane");

            let offset = OCTAVE_OFFSETS[degree] + adjustments[degree];

            voice.octave.retarget(offset, samples);
        });

        self.voicing = destination;
    }

    #[inline]
    pub fn next_sample(&mut self, harmony: &HarmonicRuntime, time: f32) -> [f32; 2] {
        let motion = at_time(time);
        self.voices.mix(|v| v.render(harmony, &motion))
    }

    #[inline]
    pub fn render(&mut self, harmony: &HarmonicRuntime) -> [f32; 2] {
        let frame = self.voices.mix(|voice| voice.render(harmony, &self.motion));
        for m in &mut self.motion {
            m.advance();
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::drift;
    use aetherwave_harmony::{context::HarmonicContext, mode::Mode, pitch::PitchClass};

    #[test]
    fn joins_an_interrupted_glide_and_tracks_the_final_sample() {
        let c = HarmonicContext::new(PitchClass::C, Mode::Ionian);
        let mut h = HarmonicRuntime::new(c).unwrap();
        h.transition_to(c.fifth(), 100).unwrap();
        for _ in 0..50 {
            h.advance();
        }
        let moving = h.resolve(PitchClass::Fs).unwrap();
        let stable = h.resolve(PitchClass::G).unwrap();
        assert!(!h.is_moving(stable));
        let mut v = DroneVoice::follow(&h, moving, 48000., -1, 1.);
        assert_eq!(v.last_frequency, h.frequency(moving) as f32 * 0.5);
        h.transition_to(c, 100).unwrap();
        let motion = drift(48000.);
        for _ in 0..=100 {
            v.render(&h, &motion);
            assert_eq!(v.last_frequency, h.frequency(moving) as f32 * 0.5);
            h.advance();
        }
        assert!(!h.is_moving(moving));
    }

    #[test]
    fn octave_offsets_produce_expected_frequencies() {
        let context = HarmonicContext::new(PitchClass::C, Mode::Ionian);
        let harmony = HarmonicRuntime::new(context).unwrap();

        // Resolve the G4 harmonic lane.
        let id = harmony.resolve(PitchClass::G).unwrap();
        let base = harmony.frequency(id) as f32;

        // Independently verify each octave displacement.
        let cases = [
            (-3, 0.125),
            (-2, 0.25),
            (-1, 0.5),
            (0, 1.0),
            (1, 2.0),
            (2, 4.0),
            (3, 8.0),
        ];

        for (offset, expected_ratio) in cases {
            let voice = DroneVoice::follow(&harmony, id, 48_000.0, offset, 1.0);

            assert_eq!(
                voice.last_frequency,
                base * expected_ratio,
                "Incorrect frequency at octave offset {offset}"
            );
        }
    }
    #[test]
    fn stationary_harmony_preserves_voicing() {
        let context = HarmonicContext::new(PitchClass::C, Mode::Ionian);

        let harmony = HarmonicRuntime::new(context).unwrap();

        for seed in 0..128 {
            let drone = Drone::seeded(&harmony, 48_000.0, seed);

            let planned = drone.plan_voicing(&harmony);

            assert_eq!(planned, drone.voicing);
        }
    }

    #[test]
    fn planning_does_not_modify_current_voicing() {
        let context = HarmonicContext::new(PitchClass::C, Mode::Ionian);

        let mut harmony = HarmonicRuntime::new(context).unwrap();

        let drone = Drone::seeded(&harmony, 48_000.0, 42);

        let original = drone.voicing;

        // Begin a ten-second harmonic transition.
        harmony.transition_to(context.fifth(), 480_000).unwrap();

        let _planned = drone.plan_voicing(&harmony);

        assert_eq!(drone.voicing, original);
    }

    #[test]
    fn destination_plan_is_stable_during_glide() {
        let context = HarmonicContext::new(PitchClass::C, Mode::Ionian);

        let mut harmony = HarmonicRuntime::new(context).unwrap();

        let drone = Drone::seeded(&harmony, 48_000.0, 42);

        harmony.transition_to(context.fifth(), 1_000).unwrap();

        let initial_plan = drone.plan_voicing(&harmony);

        // Advance halfway through the harmonic trajectory.
        for _ in 0..500 {
            harmony.advance();
        }

        let midpoint_plan = drone.plan_voicing(&harmony);

        assert_eq!(initial_plan, midpoint_plan);
    }

    #[test]
    fn octave_transition_preserves_initial_frequency() {
        let context = HarmonicContext::new(PitchClass::C, Mode::Ionian);

        let harmony = HarmonicRuntime::new(context).unwrap();
        let id = harmony.resolve(PitchClass::G).unwrap();

        let mut voice = DroneVoice::follow(&harmony, id, 48_000.0, -2, 1.0);

        let original = voice.last_frequency;

        // Begin a one-second upward octave glide.
        voice.octave.retarget(-1, 48_000);

        voice.synchronise(&harmony);

        // Scheduling must not immediately change the pitch.
        assert_eq!(voice.last_frequency, original);
    }

    #[test]
    fn rendered_octave_glide_reaches_destination() {
        let context = HarmonicContext::new(PitchClass::C, Mode::Ionian);

        let harmony = HarmonicRuntime::new(context).unwrap();
        let id = harmony.resolve(PitchClass::G).unwrap();

        let mut voice = DroneVoice::follow(&harmony, id, 48_000.0, -2, 1.0);

        let motion = drift(48_000.0);

        voice.octave.retarget(-1, 1_000);

        for _ in 0..1_000 {
            voice.render(&harmony, &motion);
        }

        // Read the completed trajectory.
        voice.synchronise(&harmony);

        let expected = (harmony.frequency(id) * 0.5) as f32;

        assert_eq!(voice.last_frequency, expected);
        assert!(!voice.octave.is_active());
    }

    #[test]
    fn transition_commits_planned_voicing() {
        let context = HarmonicContext::new(PitchClass::C, Mode::Ionian);

        let mut harmony = HarmonicRuntime::new(context).unwrap();

        let mut drone = Drone::seeded(&harmony, 48_000.0, 42);

        harmony.transition_to(context.fifth(), 2_048).unwrap();

        let planned = drone.plan_voicing(&harmony);

        drone.transition_voicing(&harmony, 2_048);

        assert_eq!(drone.voicing, planned);
    }

    #[test]
    fn interrupted_octave_glide_preserves_audible_ratio() {
        let context = HarmonicContext::new(PitchClass::C, Mode::Ionian);

        let harmony = HarmonicRuntime::new(context).unwrap();
        let id = harmony.resolve(PitchClass::G).unwrap();

        let mut voice = DroneVoice::follow(&harmony, id, 48_000.0, -2, 1.0);

        let motion = drift(48_000.0);

        voice.octave.retarget(0, 1_000);

        for _ in 0..350 {
            voice.render(&harmony, &motion);
        }

        let audible = voice.octave.current();

        // Reverse direction before reaching the destination.
        voice.octave.retarget(-2, 500);

        assert_eq!(voice.octave.current(), audible);
    }
}
