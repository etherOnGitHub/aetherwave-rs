use crate::{context::HarmonicContext, registry::LANE_COUNT, trajectory::PitchTrajectory};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceSnapshot {
    pub origin_hz: f32,
    pub current_hz: f32,
    pub target_hz: f32,
    pub cents_displacement: f32,
}

impl From<&PitchTrajectory> for VoiceSnapshot {
    fn from(trajectory: &PitchTrajectory) -> Self {
        Self {
            origin_hz: trajectory.origin_hz() as f32,
            current_hz: trajectory.current_hz() as f32,
            target_hz: trajectory.target_hz() as f32,
            cents_displacement: trajectory.cents_displacement() as f32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicSnapshot {
    pub target_context: HarmonicContext,
    pub settled_context: HarmonicContext,
    pub voices: [VoiceSnapshot; LANE_COUNT],
    pub active_mask: u8,
    pub progress: f32,
    pub remaining_samples: u32,
}

impl HarmonicSnapshot {
    #[inline]
    pub const fn is_transitioning(&self) -> bool {
        self.active_mask != 0
    }

    #[inline]
    pub const fn moving_voice_count(&self) -> u32 {
        self.active_mask.count_ones()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mode::Mode, pitch::PitchClass};

    #[test]
    fn settled_snapshot_clears_previous_glide() {
        let mut pitch = PitchTrajectory::new(440.0).unwrap();
        pitch.retarget(880.0, 1).unwrap();
        pitch.advance();
        assert_eq!(
            VoiceSnapshot::from(&pitch),
            VoiceSnapshot {
                origin_hz: 880.0,
                current_hz: 880.0,
                target_hz: 880.0,
                cents_displacement: 0.0,
            }
        );
    }

    #[test]
    fn octave_midpoints_preserve_direction_and_pitch() {
        // Half an octave is a frequency ratio of sqrt(2) in either direction.
        for (target, ratio, cents) in [
            (880.0, std::f32::consts::SQRT_2, 600.0),
            (220.0, std::f32::consts::FRAC_1_SQRT_2, -600.0),
        ] {
            let mut pitch = PitchTrajectory::new(440.0).unwrap();
            pitch.retarget(target, 2).unwrap();
            pitch.advance();
            let voice = VoiceSnapshot::from(&pitch);
            assert_eq!(voice.origin_hz, 440.0);
            assert_eq!(voice.target_hz, target as f32);
            assert!((voice.current_hz - 440.0 * ratio).abs() < 0.0001);
            assert!((voice.cents_displacement - cents).abs() < 0.0001);
        }
    }

    #[test]
    fn interrupted_glide_keeps_previous_snapshot_independent() {
        let mut pitch = PitchTrajectory::new(440.0).unwrap();
        pitch.retarget(880.0, 4).unwrap();
        pitch.advance();
        let before = VoiceSnapshot::from(&pitch);
        pitch.retarget(330.0, 8).unwrap();
        let after = VoiceSnapshot::from(&pitch);
        assert_eq!(before.target_hz, 880.0);
        assert_eq!(after.target_hz, 330.0);
        assert_eq!(after.origin_hz, before.current_hz);
        assert_eq!(after.current_hz, before.current_hz);
        assert_eq!(after.cents_displacement, 0.0);
    }

    #[test]
    fn movement_helpers_cover_every_valid_lane_mask() {
        let context = HarmonicContext::new(PitchClass::C, Mode::Ionian);
        let pitch = PitchTrajectory::new(440.0).unwrap();
        // Isolate the mask helpers from trajectory generation.
        for mask in 0..(1_u16 << LANE_COUNT) {
            let snapshot = HarmonicSnapshot {
                target_context: context,
                settled_context: context,
                voices: [VoiceSnapshot::from(&pitch); LANE_COUNT],
                active_mask: mask as u8,
                progress: 1.0,
                remaining_samples: 0,
            };
            let moving = (0..LANE_COUNT).filter(|i| mask & (1 << i) != 0).count();
            assert_eq!(snapshot.is_transitioning(), moving > 0);
            assert_eq!(snapshot.moving_voice_count() as usize, moving);
        }
    }
}
