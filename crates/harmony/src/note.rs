use crate::pitch::PitchClass;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    pitch: PitchClass,
    octave: i8,
}

impl Note {
    pub const fn new(pitch: PitchClass, octave: i8) -> Option<Self> {
        let note = Self { pitch, octave };

        if note.midi() < 0 || note.midi() > 127 {
            return None;
        }

        Some(note)
    }

    pub const fn pitch(self) -> PitchClass {
        self.pitch
    }

    pub const fn octave(self) -> i8 {
        self.octave
    }

    pub const fn midi(self) -> i16 {
        (self.octave as i16 + 1) * 12 + self.pitch as i16
    }

    pub fn frequency(self) -> f64 {
        440.0 * 2.0_f64.powf((f64::from(self.midi()) - 69.0) / 12.0)
    }

    pub const fn from_midi(midi: i16) -> Option<Self> {
        if midi < 0 || midi > 127 {
            return None;
        }

        let pitch = PitchClass::from_index((midi % 12) as u8);

        let octave = (midi / 12) as i8 - 1;

        Some(Self { pitch, octave })
    }

    pub const fn transpose(self, semitones: i8) -> Option<Self> {
        Self::from_midi(self.midi() + semitones as i16)
    }

    pub const fn transpose_octaves(self, octaves: i8) -> Option<Self> {
        Self::from_midi(self.midi() + octaves as i16 * 12)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_round_trip_preserves_every_note() {
        for midi in 0..=127 {
            let note = Note::from_midi(midi).unwrap();

            assert_eq!(note.midi(), midi);
        }
    }

    #[test]
    fn rejects_invalid_midi_notes() {
        assert!(Note::from_midi(-1).is_none());
        assert!(Note::from_midi(128).is_none());
        assert!(Note::new(PitchClass::C, -2).is_none());
        assert!(Note::new(PitchClass::Gs, 9).is_none());
    }

    #[test]
    fn concert_pitch_is_440_hz() {
        let note = Note::new(PitchClass::A, 4).unwrap();

        assert_eq!(note.midi(), 69);
        assert_eq!(note.frequency(), 440.0);
    }

    #[test]
    fn octave_transposition_preserves_pitch() {
        let note = Note::new(PitchClass::G, 3).unwrap();
        let higher = note.transpose_octaves(1).unwrap();

        assert_eq!(higher.pitch(), PitchClass::G);
        assert_eq!(higher.octave(), 4);

        assert!((higher.frequency() - note.frequency() * 2.0).abs() < 1e-10);
    }

    #[test]
    fn semitone_transposition_crosses_octaves() {
        let b3 = Note::new(PitchClass::B, 3).unwrap();
        let c4 = Note::new(PitchClass::C, 4).unwrap();

        assert_eq!(b3.transpose(1), Some(c4));
        assert_eq!(c4.transpose(-1), Some(b3));
    }

    #[test]
    fn transposition_rejects_out_of_range_notes() {
        let lowest = Note::from_midi(0).unwrap();
        let highest = Note::from_midi(127).unwrap();

        assert!(lowest.transpose(-1).is_none());
        assert!(highest.transpose(1).is_none());

        assert!(lowest.transpose_octaves(i8::MIN).is_none());
        assert!(highest.transpose_octaves(i8::MAX).is_none());
    }
}
