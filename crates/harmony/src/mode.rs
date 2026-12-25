use crate::scale::Scale;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Mode {
    #[default]
    Ionian = 0,
    Dorian = 2,
    Phyrigian = 4,
    Lydian = 5,
    Mixolydian = 7,
    Aeolian = 9,
    Locrian = 11,
}

impl Mode {
    pub const ALL: [Self; 7] = [
        Self::Ionian,
        Self::Dorian,
        Self::Phyrigian,
        Self::Lydian,
        Self::Mixolydian,
        Self::Aeolian,
        Self::Locrian,
    ];

    pub const fn scale(self) -> Scale {
        Scale::MAJOR.transpose(12 - self as u8)
    }
}
