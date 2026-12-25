pub const PITCH_COUNT: usize = 12;

pub const CHROMATIC_MASK: u16 = 0x0FFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PitchClass {
    C = 0,
    Cs = 1,
    D = 2,
    Ds = 3,
    E = 4,
    F = 5,
    Fs = 6,
    G = 7,
    Gs = 8,
    A = 9,
    As = 10,
    B = 11,
}

impl PitchClass {
    #[inline]
    pub const fn mask(self) -> u16 {
        1u16 << (self as u8)
    }
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const ALL: [Self; PITCH_COUNT] = [
        Self::C,
        Self::Cs,
        Self::D,
        Self::Ds,
        Self::E,
        Self::F,
        Self::Fs,
        Self::G,
        Self::Gs,
        Self::A,
        Self::As,
        Self::B,
    ];

    pub const fn from_index(index: u8) -> Self {
        Self::ALL[(index % 12) as usize]
    }

    pub const fn transpose(self, semitones: u8) -> Self {
        Self::from_index(self as u8 + semitones % 12)
    }

    pub const fn fifth(self) -> Self {
        self.transpose(7)
    }

    pub const fn fourth(self) -> Self {
        self.transpose(5)
    }

    #[inline]
    pub const fn signed_distance(self, target: Self) -> i8 {
        let difference = target as i8 - self as i8;

        (difference + 18) % 12 - 6
    }

    #[inline]
    pub const fn distance(self, target: Self) -> u8 {
        self.signed_distance(target).unsigned_abs()
    }
}
