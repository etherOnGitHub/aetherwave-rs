use crate::pitch::{CHROMATIC_MASK, PitchClass};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct Scale(u16);

impl Scale {
    pub const MAJOR: Self = Self(0b1010_1011_0101);
    pub const MINOR: Self = Self(0b0101_1010_1101);
    pub const fn new(mask: u16) -> Self {
        Self(mask & CHROMATIC_MASK)
    }

    pub const fn bits(self) -> u16 {
        self.0
    }

    pub const fn contains(self, pitch: PitchClass) -> bool {
        self.0 & pitch.mask() != 0
    }

    pub const fn len(self) -> u32 {
        self.0.count_ones()
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn transpose(self, semitones: u8) -> Self {
        let shift = semitones % 12;

        Self::new((self.0 << shift) | (self.0 >> (12 - shift)))
    }

    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}
