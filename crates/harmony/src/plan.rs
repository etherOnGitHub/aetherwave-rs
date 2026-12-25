use crate::{
    assignment::MAX_MOVING_PITCHES, context::HarmonicContext, pitch::PitchClass, registry::PitchId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneMovement {
    pub id: PitchId,
    pub source: PitchClass,
    pub target: PitchClass,
    pub semitones: i8,
}

impl LaneMovement {
    pub const fn cents(self) -> i16 {
        self.semitones as i16 * 100
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionPlan {
    pub(crate) source: HarmonicContext,
    pub(crate) target: HarmonicContext,
    pub(crate) movements: [Option<LaneMovement>; MAX_MOVING_PITCHES],
    pub(crate) len: usize,
    pub(crate) revision: u64,
}

impl TransitionPlan {
    pub const fn source(&self) -> HarmonicContext {
        self.source
    }

    pub const fn target(&self) -> HarmonicContext {
        self.target
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn movements(&self) -> impl Iterator<Item = &LaneMovement> {
        self.movements[..self.len].iter().flatten()
    }
}
