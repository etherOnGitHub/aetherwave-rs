use crate::{
    context::HarmonicContext,
    pitch::PitchClass,
    registry::{LANE_COUNT, PitchId, PitchRegistry, TransitionError},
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
            let midi = 60 + lane.pitch.index() as u8;

            let frequency = Self::midi_to_hz(midi);

            trajectories[lane.id.index()] = PitchTrajectory::new(frequency)?;
        }

        Ok(Self {
            registry,
            trajectories,
            active_mask: 0,
            settled_context: context,
        })
    }

    fn midi_to_hz(note: u8) -> f64 {
        440.0 * 2.0_f64.powf((f64::from(note) - 69.0) / 12.0)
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

    pub fn transition_to(
        &mut self,
        target: HarmonicContext,
        samples: u32,
    ) -> Result<(), RuntimeError> {
        let plan = self.registry.plan_transition(target)?;
        let mut trajectories = self.trajectories;

        for movement in plan.movements() {
            let index = movement.id.index();

            trajectories[index].retarget_cents(movement.cents(), samples)?;
        }

        for trajectory in &mut trajectories {
            if trajectory.is_active() {
                let destination = trajectory.target_hz();

                trajectory.retarget(destination, samples)?;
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

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "Expected {expected}, received {actual}"
        );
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
}
