use crate::{
    context::HarmonicContext,
    note::Note,
    pitch::PitchClass,
    registry::{LANE_COUNT, PitchId, PitchRegistry, TransitionError},
    snapshot::{HarmonicSnapshot, VoiceSnapshot},
    trajectory::{PitchTrajectory, TrajectoryError},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeError {
    Transition(TransitionError),
    Trajectory(TrajectoryError),
}

impl From<TransitionError> for RuntimeError {
    fn from(error: TransitionError) -> Self {
        Self::Transition(error)
    }
}

impl From<TrajectoryError> for RuntimeError {
    fn from(error: TrajectoryError) -> Self {
        Self::Trajectory(error)
    }
}

#[derive(Debug, Clone)]
pub struct HarmonicRuntime {
    registry: PitchRegistry,
    trajectories: [PitchTrajectory; LANE_COUNT],
    active_mask: u8,
    settled_context: HarmonicContext,
}

impl HarmonicRuntime {
    pub fn new(context: HarmonicContext) -> Result<Self, RuntimeError> {
        let registry = PitchRegistry::new(context);
        let mut trajectories = [PitchTrajectory::new(440.0)?; LANE_COUNT];

        for lane in registry.lanes() {
            let note = Note::new(lane.pitch, 4).expect("Every pitch class is valid in octave 4");

            trajectories[lane.id.index()] = PitchTrajectory::new(note.frequency())?;
        }

        Ok(Self {
            registry,
            trajectories,
            active_mask: 0,
            settled_context: context,
        })
    }

    pub fn snapshot(&self) -> HarmonicSnapshot {
        let voices = std::array::from_fn(|index| VoiceSnapshot::from(&self.trajectories[index]));
        HarmonicSnapshot {
            target_context: self.context(),
            settled_context: self.settled_context(),
            voices,
            active_mask: self.active_mask(),
            progress: self.transition_progress() as f32,
            remaining_samples: self.remaining_samples(),
        }
    }

    #[inline]
    pub const fn context(&self) -> HarmonicContext {
        self.registry.context()
    }

    #[inline]
    pub const fn settled_context(&self) -> HarmonicContext {
        self.settled_context
    }

    #[inline]
    pub fn resolve(&self, pitch: PitchClass) -> Option<PitchId> {
        self.registry.resolve(pitch)
    }

    #[inline]
    pub fn frequency(&self, id: PitchId) -> f64 {
        self.trajectories[id.index()].current_hz()
    }

    #[inline]
    pub fn target_frequency(&self, id: PitchId) -> f64 {
        self.trajectories[id.index()].target_hz()
    }

    #[inline]
    pub fn is_moving(&self, id: PitchId) -> bool {
        self.active_mask & (1u8 << id.index()) != 0
    }

    #[inline]
    pub const fn is_transitioning(&self) -> bool {
        self.active_mask != 0
    }

    #[inline]
    pub const fn active_mask(&self) -> u8 {
        self.active_mask
    }

    #[inline]
    pub fn remaining_samples(&self) -> u32 {
        if self.active_mask == 0 {
            return 0;
        }
        let index = self.active_mask.trailing_zeros() as usize;

        self.trajectories[index].remaining()
    }

    #[inline]
    pub fn transition_progress(&self) -> f64 {
        if self.active_mask == 0 {
            return 1.0;
        }

        let index = self.active_mask.trailing_zeros() as usize;

        self.trajectories[index].progress()
    }

    fn register_target(pitch: PitchClass, current_hz: f64) -> f64 {
        let lowest = Note::new(PitchClass::Fs, 3).expect("F#3 is a valid note");

        let offset = (pitch as i16 - lowest.pitch() as i16).rem_euclid(12);

        let lower = Note::from_midi(lowest.midi() + offset)
            .expect("Lower register candidate must be valid");

        let lower_hz = lower.frequency();

        let midpoint = lower_hz * std::f64::consts::SQRT_2;

        if current_hz < midpoint {
            lower_hz
        } else {
            lower_hz * 2.0
        }
    }

    pub fn transition_to(
        &mut self,
        target: HarmonicContext,
        samples: u32,
    ) -> Result<(), RuntimeError> {
        let plan = self.registry.plan_transition(target)?;
        let mut trajectories = self.trajectories;

        let mut destinations = trajectories.map(|t| t.is_active().then_some(t.target_hz()));
        for movement in plan.movements() {
            let i = movement.id.index();
            destinations[i] = Some(Self::register_target(
                movement.target,
                trajectories[i].current_hz(),
            ));
        }
        for (trajectory, destination) in trajectories.iter_mut().zip(destinations) {
            if let Some(hz) = destination {
                trajectory.retarget(hz, samples)?;
            }
        }

        self.registry.commit_transition(&plan)?;

        self.trajectories = trajectories;

        self.active_mask = 0;

        for (index, trajectory) in self.trajectories.iter().enumerate() {
            if trajectory.is_active() {
                self.active_mask |= 1u8 << index;
            }
        }

        if self.active_mask == 0 {
            self.settled_context = self.registry.context();
        }

        Ok(())
    }

    #[inline]
    pub fn advance(&mut self) {
        if self.active_mask == 0 {
            return;
        }

        let mut bits = self.active_mask;

        while bits != 0 {
            let index = bits.trailing_zeros() as usize;

            let trajectory = &mut self.trajectories[index];

            trajectory.advance();

            if !trajectory.is_active() {
                self.active_mask &= !(1u8 << index);
            }

            bits &= bits - 1;
        }

        if self.active_mask == 0 {
            self.settled_context = self.registry.context();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::Mode;

    fn major(root: PitchClass) -> HarmonicContext {
        HarmonicContext::new(root, Mode::Ionian)
    }

    fn runtime() -> HarmonicRuntime {
        HarmonicRuntime::new(major(PitchClass::C)).unwrap()
    }

    #[test]
    fn snapshot_tracks_the_departing_lane_until_the_exact_final_sample() {
        let mut h = runtime();
        let start = h.snapshot();
        let f = h.resolve(PitchClass::F).unwrap();
        let g = major(PitchClass::G);
        assert_eq!(start.progress, 1.0);
        assert_eq!(start.remaining_samples, 0);
        assert!(!start.is_transitioning());

        // F moves to F sharp while the other six lanes stay fixed.
        h.transition_to(g, 8).unwrap();
        for elapsed in 0..8 {
            let s = h.snapshot();
            assert_eq!(s.target_context, g);
            assert_eq!(s.settled_context, major(PitchClass::C));
            assert_eq!(s.active_mask, 1 << f.index());
            assert_eq!(s.remaining_samples, 8 - elapsed);
            assert_eq!(s.progress, elapsed as f32 / 8.0);
            for (i, voice) in s.voices.iter().enumerate() {
                if i == f.index() {
                    assert_eq!(voice.current_hz, h.frequency(f) as f32);
                    assert_eq!(voice.target_hz, h.target_frequency(f) as f32);
                    assert!((voice.cents_displacement - 12.5 * elapsed as f32).abs() < 0.001);
                } else {
                    assert_eq!(*voice, start.voices[i]);
                }
            }
            h.advance();
        }
        let end = h.snapshot();
        assert_eq!(end.target_context, g);
        assert_eq!(end.settled_context, g);
        assert_eq!(end.progress, 1.0);
        assert_eq!(end.remaining_samples, 0);
        assert!(!end.is_transitioning());
    }

    #[test]
    fn snapshot_clock_matches_all_active_lanes_after_interruption() {
        let mut h = runtime();
        h.transition_to(major(PitchClass::G), 32).unwrap();
        h.advance();
        let before = h.snapshot();
        // The moving F sharp and newly moving C sharp share the new clock.
        h.transition_to(major(PitchClass::D), 16).unwrap();
        for elapsed in 0..16 {
            let s = h.snapshot();
            assert_eq!(s.moving_voice_count(), 2);
            assert_eq!(s.remaining_samples, 16 - elapsed);
            assert_eq!(s.progress, elapsed as f32 / 16.0);
            for (i, t) in h.trajectories.iter().enumerate() {
                if t.is_active() {
                    assert_eq!(s.voices[i].origin_hz, before.voices[i].current_hz);
                    assert_eq!(s.remaining_samples, t.remaining());
                    assert_eq!(s.progress, t.progress() as f32);
                }
            }
            h.advance();
        }
        assert_eq!(h.snapshot().settled_context, major(PitchClass::D));
    }

    #[test]
    fn snapshot_clears_pending_motion_on_instant_retarget() {
        let mut h = runtime();
        h.transition_to(major(PitchClass::D), 16).unwrap();
        h.advance();
        let target = major(PitchClass::G);
        h.transition_to(target, 0).unwrap();
        let s = h.snapshot();
        assert_eq!(s.target_context, target);
        assert_eq!(s.settled_context, target);
        assert_eq!(s.remaining_samples, 0);
        assert_eq!(s.progress, 1.0);
        assert_eq!(s.active_mask, 0);
        for v in s.voices {
            assert_eq!(v.origin_hz, v.current_hz);
            assert_eq!(v.current_hz, v.target_hz);
            assert_eq!(v.cents_displacement, 0.0);
        }
    }

    #[test]
    fn repeated_snapshots_leave_pitch_trajectories_bit_identical() {
        let mut observed = runtime();
        let mut control = runtime();
        for (root, samples, steps) in [(PitchClass::D, 512, 151), (PitchClass::F, 256, 300)] {
            observed.transition_to(major(root), samples).unwrap();
            control.transition_to(major(root), samples).unwrap();
            for _ in 0..steps {
                assert_eq!(observed.snapshot(), observed.snapshot());
                observed.advance();
                control.advance();
                // Compare full precision, since f32 snapshots could hide drift.
                for (a, b) in observed.trajectories.iter().zip(&control.trajectories) {
                    assert_eq!(a.current_hz().to_bits(), b.current_hz().to_bits());
                    assert_eq!(a.remaining(), b.remaining());
                }
            }
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "Expected {expected}, received {actual}"
        );
    }

    #[test]
    fn repeated_fifths_preserve_register_and_pitch_classes() {
        for forward in [true, false] {
            let mut h = runtime();
            for step in 1..=10_000 {
                let target = if forward {
                    h.context().fifth()
                } else {
                    h.context().fourth()
                };
                h.transition_to(target, 0).unwrap();
                for pitch in PitchClass::ALL {
                    let id = h.resolve(pitch);
                    assert_eq!(id.is_some(), target.scale().contains(pitch));
                    if let Some(id) = id {
                        let note = 69.0 + 12.0 * (h.frequency(id) / 440.0).log2();
                        assert_close(note, note.round());
                        assert_eq!(note.round() as usize % 12, pitch.index());
                        assert!(
                            (54.0..=77.0).contains(&note.round()),
                            "step {step}, MIDI {note}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn register_boundary_glides_and_can_be_interrupted() {
        let mut h = runtime();
        for _ in 0..48 {
            h.transition_to(h.context().fifth(), 0).unwrap();
        }
        let id = h.resolve(PitchClass::F).unwrap();
        let start = h.frequency(id);
        h.transition_to(h.context().fifth(), 100).unwrap();
        assert_eq!(h.resolve(PitchClass::Fs), Some(id));
        assert_eq!(start, h.frequency(id));
        let expected = Note::new(PitchClass::Fs, 4).unwrap();

        assert_close(h.target_frequency(id), expected.frequency());
        for _ in 0..25 {
            h.advance();
        }
        let current = h.frequency(id);
        assert!(current < start);
        h.transition_to(h.context().fourth(), 75).unwrap();
        assert_eq!(h.frequency(id), current);
        for _ in 0..74 {
            h.advance();
        }
        assert!(h.is_moving(id));
        h.advance();
        assert_close(h.frequency(id), start);
    }

    #[test]
    fn initial_frequencies_are_correct() {
        let runtime = runtime();

        let a = runtime.resolve(PitchClass::A).unwrap();

        assert_close(runtime.frequency(a), 440.0);

        let c = runtime.resolve(PitchClass::C).unwrap();

        assert_close(runtime.frequency(c), 261.6255653005986);

        assert_eq!(runtime.active_mask(), 0);
    }

    #[test]
    fn stationary_runtime_does_not_change_frequency() {
        let mut runtime = runtime();

        let id = runtime.resolve(PitchClass::A).unwrap();

        let before = runtime.frequency(id);

        for _ in 0..48_000 {
            runtime.advance();
        }

        assert_eq!(runtime.frequency(id), before);
        assert!(!runtime.is_transitioning());
    }

    #[test]
    fn only_departing_lanes_are_activated() {
        let mut runtime = runtime();

        runtime.transition_to(major(PitchClass::D), 100).unwrap();

        // C and F occupy lane IDs zero and three.
        assert_eq!(runtime.active_mask(), 0b0000_1001);

        assert_eq!(runtime.active_mask().count_ones(), 2);
    }

    #[test]
    fn shared_pitches_remain_stationary() {
        let mut runtime = runtime();

        let id = runtime.resolve(PitchClass::G).unwrap();

        let before = runtime.frequency(id);

        runtime.transition_to(major(PitchClass::D), 100).unwrap();

        for _ in 0..100 {
            runtime.advance();
        }

        assert_eq!(runtime.frequency(id), before);
    }

    #[test]
    fn persistent_identity_survives_transition() {
        let mut runtime = runtime();

        let original_id = runtime.resolve(PitchClass::F).unwrap();

        runtime.transition_to(major(PitchClass::D), 100).unwrap();

        assert_eq!(runtime.resolve(PitchClass::Fs), Some(original_id));

        assert!(runtime.is_moving(original_id));

        for _ in 0..100 {
            runtime.advance();
        }

        assert_close(runtime.frequency(original_id), 369.9944227116344);

        assert!(!runtime.is_moving(original_id));
    }

    #[test]
    fn transition_completes_at_exact_sample() {
        let mut runtime = runtime();

        let target = major(PitchClass::D);

        runtime.transition_to(target, 100).unwrap();

        for _ in 0..99 {
            runtime.advance();
        }

        assert!(runtime.is_transitioning());

        assert_eq!(runtime.settled_context(), major(PitchClass::C));

        runtime.advance();

        assert!(!runtime.is_transitioning());
        assert_eq!(runtime.active_mask(), 0);
        assert_eq!(runtime.settled_context(), target);
    }

    #[test]
    fn interrupted_transition_preserves_frequency() {
        let mut runtime = runtime();

        let id = runtime.resolve(PitchClass::F).unwrap();

        let original = runtime.frequency(id);

        runtime.transition_to(major(PitchClass::D), 100).unwrap();

        for _ in 0..50 {
            runtime.advance();
        }

        let before = runtime.frequency(id);

        runtime.transition_to(major(PitchClass::C), 100).unwrap();

        // No instantaneous frequency discontinuity.
        assert_eq!(runtime.frequency(id), before);

        for _ in 0..100 {
            runtime.advance();
        }

        assert_close(runtime.frequency(id), original);
        assert!(!runtime.is_transitioning());
    }

    #[test]
    fn interrupted_shared_lane_continues_moving() {
        let mut runtime = runtime();

        let id = runtime.resolve(PitchClass::F).unwrap();

        runtime.transition_to(major(PitchClass::D), 100).unwrap();

        for _ in 0..50 {
            runtime.advance();
        }

        let before = runtime.frequency(id);

        // D major and A major both contain F sharp.
        runtime.transition_to(major(PitchClass::A), 200).unwrap();

        assert_eq!(runtime.frequency(id), before);
        assert!(runtime.is_moving(id));

        for _ in 0..199 {
            runtime.advance();
        }

        assert!(runtime.is_moving(id));

        runtime.advance();

        assert_close(runtime.frequency(id), 369.9944227116344);

        assert!(!runtime.is_transitioning());
    }

    #[test]
    fn immediate_transition_finishes_without_advancement() {
        let mut runtime = runtime();

        let target = major(PitchClass::D);

        runtime.transition_to(target, 0).unwrap();

        assert_eq!(runtime.context(), target);
        assert_eq!(runtime.settled_context(), target);
        assert_eq!(runtime.active_mask(), 0);
    }

    #[test]
    fn zero_duration_interrupt_finishes_existing_glides() {
        let mut runtime = runtime();

        runtime.transition_to(major(PitchClass::D), 100).unwrap();

        runtime.advance();

        let target = major(PitchClass::A);

        runtime.transition_to(target, 0).unwrap();

        assert_eq!(runtime.active_mask(), 0);
        assert_eq!(runtime.settled_context(), target);

        let id = runtime.resolve(PitchClass::Fs).unwrap();

        assert_close(runtime.frequency(id), runtime.target_frequency(id));
    }

    #[test]
    fn relative_mode_change_requires_no_glide() {
        let mut runtime = runtime();

        let target = HarmonicContext::new(PitchClass::D, Mode::Dorian);

        runtime.transition_to(target, 100).unwrap();

        assert!(!runtime.is_transitioning());
        assert_eq!(runtime.settled_context(), target);
    }

    #[test]
    fn register_target_selects_nearest_octave() {
        let g3 = Note::new(PitchClass::G, 3).unwrap();
        let g4 = Note::new(PitchClass::G, 4).unwrap();

        // A low frequency should resolve to G3.
        assert_close(
            HarmonicRuntime::register_target(PitchClass::G, 180.0),
            g3.frequency(),
        );

        // A higher frequency should resolve to G4.
        assert_close(
            HarmonicRuntime::register_target(PitchClass::G, 400.0),
            g4.frequency(),
        );

        // An exact midpoint should prefer the upper octave.
        let midpoint = g3.frequency() * std::f64::consts::SQRT_2;

        assert_close(
            HarmonicRuntime::register_target(PitchClass::G, midpoint),
            g4.frequency(),
        );
    }
}
