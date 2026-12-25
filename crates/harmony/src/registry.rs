use crate::{
    assignment::{AssignmentError, MAX_MOVING_PITCHES, assign_pitches},
    context::HarmonicContext,
    pitch::{PITCH_COUNT, PitchClass},
    plan::{LaneMovement, TransitionPlan},
};

pub const LANE_COUNT: usize = 7;

const INVALID_LANE: u8 = u8::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct PitchId(u8);

impl PitchId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchLane {
    pub id: PitchId,
    pub pitch: PitchClass,
}

#[derive(Debug, Clone)]
pub struct PitchRegistry {
    context: HarmonicContext,
    lanes: [PitchLane; LANE_COUNT],
    lookup: [u8; PITCH_COUNT],
    revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionError {
    Assignment(AssignmentError),
    MissingPitch(PitchClass),
    StalePlan,
}

impl From<AssignmentError> for TransitionError {
    fn from(error: AssignmentError) -> Self {
        Self::Assignment(error)
    }
}

impl PitchRegistry {
    pub fn new(context: HarmonicContext) -> Self {
        let mut lanes = [PitchLane {
            id: PitchId(0),
            pitch: PitchClass::C,
        }; LANE_COUNT];

        let mut lookup = [INVALID_LANE; PITCH_COUNT];

        let mut bits = context.scale().bits();

        let mut index = 0usize;

        while bits != 0 {
            let pitch = PitchClass::from_index(bits.trailing_zeros() as u8);

            let id = PitchId(index as u8);

            lanes[index] = PitchLane { id, pitch };

            lookup[pitch.index()] = id.0;

            bits &= bits - 1;

            index += 1;
        }

        Self {
            context,
            lanes,
            lookup,
            revision: 0,
        }
    }

    pub const fn context(&self) -> HarmonicContext {
        self.context
    }

    #[inline]
    pub fn lane(&self, id: PitchId) -> &PitchLane {
        &self.lanes[id.index()]
    }

    #[inline]
    pub fn resolve(&self, pitch: PitchClass) -> Option<PitchId> {
        let id = self.lookup[pitch.index()];

        if id == INVALID_LANE {
            None
        } else {
            Some(PitchId(id))
        }
    }

    pub const fn lanes(&self) -> &[PitchLane; LANE_COUNT] {
        &self.lanes
    }

    pub fn plan_transition(
        &self,
        target: HarmonicContext,
    ) -> Result<TransitionPlan, TransitionError> {
        let transition = self.context.transition_to(target);
        let assignment = assign_pitches(transition)?;
        let mut movements = [None; MAX_MOVING_PITCHES];
        for (index, movement) in assignment.movements().iter().enumerate() {
            let id = self
                .resolve(movement.source)
                .ok_or(TransitionError::MissingPitch(movement.source))?;
            movements[index] = Some(LaneMovement {
                id,
                source: movement.source,
                target: movement.target,
                semitones: movement.semitones,
            });
        }
        Ok(TransitionPlan {
            source: self.context,
            target,
            movements,
            len: assignment.len(),
            revision: self.revision,
        })
    }

    pub fn commit_transition(&mut self, plan: &TransitionPlan) -> Result<(), TransitionError> {
        if plan.revision != self.revision || plan.source() != self.context {
            return Err(TransitionError::StalePlan);
        };

        for movement in plan.movements() {
            if self.lane(movement.id).pitch != movement.source {
                return Err(TransitionError::StalePlan);
            }
        }

        for movement in plan.movements() {
            self.lookup[movement.source.index()] = INVALID_LANE;
        }

        for movement in plan.movements() {
            let index = movement.id.index();

            self.lanes[index].pitch = movement.target;

            self.lookup[movement.target.index()] = index as u8;
        }

        self.context = plan.target();

        self.revision = self.revision.wrapping_add(1);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::Mode;

    fn registry() -> PitchRegistry {
        PitchRegistry::new(HarmonicContext::new(PitchClass::C, Mode::Ionian))
    }

    #[test]
    fn registry_contains_seven_lanes() {
        assert_eq!(registry().lanes().len(), 7);
    }

    #[test]
    fn active_pitch_resolves_correctly() {
        let registry = registry();

        let id = registry.resolve(PitchClass::F).unwrap();

        assert_eq!(id.index(), 3);
        assert_eq!(registry.lane(id).pitch, PitchClass::F);
    }

    #[test]
    fn inactive_pitch_returns_none() {
        assert_eq!(registry().resolve(PitchClass::Fs), None);
    }

    #[test]
    fn all_contexts_have_consistent_lookups() {
        for root in PitchClass::ALL {
            for mode in Mode::ALL {
                let context = HarmonicContext::new(root, mode);
                let registry = PitchRegistry::new(context);

                for pitch in PitchClass::ALL {
                    let result = registry.resolve(pitch);

                    assert_eq!(result.is_some(), context.scale().contains(pitch));

                    if let Some(id) = result {
                        assert_eq!(registry.lane(id).pitch, pitch);
                    }
                }
            }
        }
    }

    #[test]
    fn lane_id_matches_storage_position() {
        let registry = registry();

        for (index, lane) in registry.lanes().iter().enumerate() {
            assert_eq!(lane.id.index(), index);
        }
    }
    #[test]
    fn planning_does_not_mutate_registry() {
        let registry = registry();

        let target = HarmonicContext::new(PitchClass::D, Mode::Ionian);

        let plan = registry.plan_transition(target).unwrap();

        assert_eq!(plan.len(), 2);
        assert_eq!(registry.context().root, PitchClass::C);
        assert!(registry.resolve(PitchClass::F).is_some());
        assert!(registry.resolve(PitchClass::Fs).is_none());
    }

    #[test]
    fn transition_preserves_persistent_identity() {
        let mut registry = registry();

        // Capture the original persistent identity.
        let original_id = registry.resolve(PitchClass::F).unwrap();

        let target = HarmonicContext::new(PitchClass::D, Mode::Ionian);

        let plan = registry.plan_transition(target).unwrap();

        registry.commit_transition(&plan).unwrap();

        // F is no longer part of the scale.
        assert!(registry.resolve(PitchClass::F).is_none());

        // F sharp inherits the original identity.
        assert_eq!(registry.resolve(PitchClass::Fs), Some(original_id));

        assert_eq!(registry.lane(original_id).pitch, PitchClass::Fs);
    }

    #[test]
    fn shared_pitches_preserve_identity() {
        let mut registry = registry();

        let original_id = registry.resolve(PitchClass::G).unwrap();

        let target = registry.context().fifth();

        let plan = registry.plan_transition(target).unwrap();

        registry.commit_transition(&plan).unwrap();

        assert_eq!(registry.resolve(PitchClass::G), Some(original_id));
    }

    #[test]
    fn stale_transition_is_rejected() {
        let mut registry = registry();

        let first = registry
            .plan_transition(registry.context().fifth())
            .unwrap();

        let second = registry
            .plan_transition(registry.context().fourth())
            .unwrap();

        registry.commit_transition(&second).unwrap();

        assert_eq!(
            registry.commit_transition(&first),
            Err(TransitionError::StalePlan)
        );
    }

    #[test]
    fn relative_mode_change_requires_no_movement() {
        let mut registry = registry();

        let target = HarmonicContext::new(PitchClass::D, Mode::Dorian);

        let plan = registry.plan_transition(target).unwrap();

        assert!(plan.is_empty());

        registry.commit_transition(&plan).unwrap();

        assert_eq!(registry.context(), target);
    }

    #[test]
    fn all_context_transitions_preserve_registry_invariants() {
        for source_root in PitchClass::ALL {
            for source_mode in Mode::ALL {
                let source = HarmonicContext::new(source_root, source_mode);

                for target_root in PitchClass::ALL {
                    for target_mode in Mode::ALL {
                        let target = HarmonicContext::new(target_root, target_mode);

                        let mut registry = PitchRegistry::new(source);

                        let plan = registry.plan_transition(target).unwrap();

                        registry.commit_transition(&plan).unwrap();

                        assert_eq!(registry.context(), target);

                        let mut observed = 0u16;

                        for (index, lane) in registry.lanes().iter().enumerate() {
                            // Persistent IDs never change.
                            assert_eq!(lane.id.index(), index);

                            // No duplicate active pitches.
                            assert_eq!(observed & lane.pitch.mask(), 0);

                            observed |= lane.pitch.mask();

                            // Reverse lookup remains consistent.
                            assert_eq!(registry.resolve(lane.pitch), Some(lane.id));
                        }

                        // Registry exactly matches target scale.
                        assert_eq!(observed, target.scale().bits());

                        // Inactive pitches must not resolve.
                        for pitch in PitchClass::ALL {
                            assert_eq!(
                                registry.resolve(pitch).is_some(),
                                target.scale().contains(pitch)
                            );
                        }
                    }
                }
            }
        }
    }
}
