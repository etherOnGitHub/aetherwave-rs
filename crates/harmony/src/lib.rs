pub mod assignment;
pub mod context;
pub mod mode;
pub mod note;
pub mod pitch;
pub mod plan;
pub mod register;
pub mod registry;
pub mod runtime;
pub mod scale;
pub mod snapshot;
pub mod trajectory;
pub mod transition;
pub mod voicing;

#[cfg(test)]
mod tests {
    use super::{pitch::PitchClass, scale::Scale, transition::ScaleTransition};

    #[test]
    fn major_scale_contains_seven_notes() {
        assert_eq!(Scale::MAJOR.len(), 7);
    }

    #[test]
    fn minor_scale_contains_seven_notes() {
        assert_eq!(Scale::MINOR.len(), 7);
    }

    #[test]
    fn octave_transposition_preserves_scale() {
        assert_eq!(Scale::MAJOR.transpose(12), Scale::MAJOR);
    }

    #[test]
    fn c_major_to_g_major() {
        let source = Scale::MAJOR;
        let target = source.transpose(7);

        let transition = ScaleTransition::new(source, target);

        assert_eq!(transition.shared.len(), 6);
        assert_eq!(transition.leaving.len(), 1);
        assert_eq!(transition.arriving.len(), 1);

        assert!(transition.leaving.contains(PitchClass::F));

        assert!(transition.arriving.contains(PitchClass::Fs));
    }

    #[test]
    fn c_major_to_d_major() {
        let transition = ScaleTransition::new(Scale::MAJOR, Scale::MAJOR.transpose(2));

        assert_eq!(transition.shared.len(), 5);
        assert_eq!(transition.leaving.len(), 2);
        assert_eq!(transition.arriving.len(), 2);
    }

    #[test]
    fn identical_scales_require_no_retuning() {
        let transition = ScaleTransition::new(Scale::MAJOR, Scale::MAJOR);

        assert_eq!(transition.shared.len(), 7);
        assert!(transition.leaving.is_empty());
        assert!(transition.arriving.is_empty());
    }

    #[test]
    fn invalid_bits_are_removed() {
        assert_eq!(Scale::new(u16::MAX).len(), 12);
    }

    use crate::{context::HarmonicContext, mode::Mode};

    #[test]
    fn all_modes_contain_seven_pitches() {
        for mode in Mode::ALL {
            assert_eq!(mode.scale().len(), 7);
        }
    }

    #[test]
    fn all_modes_contain_the_root() {
        for mode in Mode::ALL {
            assert!(mode.scale().contains(PitchClass::C));
        }
    }

    #[test]
    fn aeolian_matches_natural_minor() {
        assert_eq!(Mode::Aeolian.scale(), Scale::MINOR);
    }

    #[test]
    fn relative_modes_share_pitch_classes() {
        let ionian = HarmonicContext::new(PitchClass::C, Mode::Ionian);

        let dorian = HarmonicContext::new(PitchClass::D, Mode::Dorian);

        assert_ne!(ionian, dorian);
        assert_eq!(ionian.scale(), dorian.scale());
    }

    #[test]
    fn circle_of_fifths_completes_full_rotation() {
        let origin = HarmonicContext::new(PitchClass::C, Mode::Ionian);

        let mut context = origin;

        for _ in 0..12 {
            context = context.fifth();
        }

        assert_eq!(context, origin);
    }

    #[test]
    fn fourth_reverses_fifth() {
        for pitch in PitchClass::ALL {
            assert_eq!(pitch.fifth().fourth(), pitch);
        }
    }

    #[test]
    fn all_contexts_produce_valid_scales() {
        for root in PitchClass::ALL {
            for mode in Mode::ALL {
                let context = HarmonicContext::new(root, mode);

                assert_eq!(context.scale().len(), 7);
                assert!(context.scale().contains(root));
            }
        }
    }

    #[test]
    fn adjacent_fifths_share_six_pitches() {
        for root in PitchClass::ALL {
            for mode in Mode::ALL {
                let context = HarmonicContext::new(root, mode);
                let transition = context.transition_to(context.fifth());

                assert_eq!(transition.shared.len(), 6);
                assert_eq!(transition.leaving.len(), 1);
                assert_eq!(transition.arriving.len(), 1);
            }
        }
    }
}
