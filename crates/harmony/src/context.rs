use crate::{mode::Mode, pitch::PitchClass, scale::Scale, transition::ScaleTransition};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarmonicContext {
    pub root: PitchClass,
    pub mode: Mode,
}

impl HarmonicContext {
    pub const fn new(root: PitchClass, mode: Mode) -> Self {
        Self { root, mode }
    }
    pub const fn scale(self) -> Scale {
        self.mode.scale().transpose(self.root as u8)
    }

    pub const fn fifth(self) -> Self {
        Self::new(self.root.fifth(), self.mode)
    }

    pub const fn fourth(self) -> Self {
        Self::new(self.root.fourth(), self.mode)
    }

    pub const fn with_mode(self, mode: Mode) -> Self {
        Self::new(self.root, mode)
    }

    pub const fn transition_to(self, target: Self) -> ScaleTransition {
        ScaleTransition::new(self.scale(), target.scale())
    }
}
