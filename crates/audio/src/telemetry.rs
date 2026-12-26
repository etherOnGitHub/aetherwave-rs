use aetherwave_harmony::{
    registry::LANE_COUNT,
    snapshot::{HarmonicSnapshot, VoiceSnapshot},
};

pub const TELEMETRY_VERSION: u8 = 1;
pub const TELEMETRY_FRAME_BYTES: usize = 128;
pub const TELEMETRY_VOICE_BYTES: usize = 16;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TelemetryVoice {
    pub origin_hz: f32,
    pub current_hz: f32,
    pub target_hz: f32,
    pub cents_displacement: f32,
}

impl From<VoiceSnapshot> for TelemetryVoice {
    fn from(voice: VoiceSnapshot) -> Self {
        Self {
            origin_hz: voice.origin_hz,
            current_hz: voice.current_hz,
            target_hz: voice.target_hz,
            cents_displacement: voice.cents_displacement,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TelemetryFrame {
    pub version: u8,
    pub voice_count: u8,
    pub active_mask: u8,
    pub target_root: u8,
    pub target_mode: u8,
    pub settled_root: u8,
    pub settled_mode: u8,
    pub reserved: u8,
    pub progress: f32,
    pub remaining_samples: u32,
    pub voices: [TelemetryVoice; LANE_COUNT],
}

impl From<HarmonicSnapshot> for TelemetryFrame {
    fn from(snapshot: HarmonicSnapshot) -> Self {
        Self {
            version: TELEMETRY_VERSION,
            voice_count: LANE_COUNT as u8,
            active_mask: snapshot.active_mask,
            target_root: snapshot.target_context.root as u8,
            target_mode: snapshot.target_context.mode as u8,
            settled_root: snapshot.settled_context.root as u8,
            settled_mode: snapshot.settled_context.mode as u8,
            reserved: 0,
            progress: snapshot.progress,
            remaining_samples: snapshot.remaining_samples,
            voices: snapshot.voices.map(TelemetryVoice::from),
        }
    }
}

const _: () = {
    assert!(std::mem::size_of::<TelemetryVoice>() == TELEMETRY_VOICE_BYTES);
    assert!(std::mem::size_of::<TelemetryFrame>() == TELEMETRY_FRAME_BYTES);
    assert!(std::mem::offset_of!(TelemetryFrame, progress) == 8);
    assert!(std::mem::offset_of!(TelemetryFrame, remaining_samples) == 12);
    assert!(std::mem::offset_of!(TelemetryFrame, voices) == 16);
};

#[cfg(test)]
mod tests {
    use super::*;
    use aetherwave_harmony::{
        context::HarmonicContext, mode::Mode, pitch::PitchClass, runtime::HarmonicRuntime,
    };
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn version_one_layout_matches_the_worklet_contract() {
        // Pin literal offsets independently of the production constants.
        assert_eq!(size_of::<TelemetryVoice>(), 16);
        assert_eq!(align_of::<TelemetryVoice>(), 4);
        assert_eq!(offset_of!(TelemetryVoice, origin_hz), 0);
        assert_eq!(offset_of!(TelemetryVoice, current_hz), 4);
        assert_eq!(offset_of!(TelemetryVoice, target_hz), 8);
        assert_eq!(offset_of!(TelemetryVoice, cents_displacement), 12);

        assert_eq!(size_of::<TelemetryFrame>(), 128);
        assert_eq!(align_of::<TelemetryFrame>(), 4);
        assert_eq!(offset_of!(TelemetryFrame, version), 0);
        assert_eq!(offset_of!(TelemetryFrame, voice_count), 1);
        assert_eq!(offset_of!(TelemetryFrame, active_mask), 2);
        assert_eq!(offset_of!(TelemetryFrame, target_root), 3);
        assert_eq!(offset_of!(TelemetryFrame, target_mode), 4);
        assert_eq!(offset_of!(TelemetryFrame, settled_root), 5);
        assert_eq!(offset_of!(TelemetryFrame, settled_mode), 6);
        assert_eq!(offset_of!(TelemetryFrame, reserved), 7);
        assert_eq!(offset_of!(TelemetryFrame, progress), 8);
        assert_eq!(offset_of!(TelemetryFrame, remaining_samples), 12);
        assert_eq!(offset_of!(TelemetryFrame, voices), 16);
    }

    #[test]
    fn every_context_encodes_the_expected_wire_identifiers() {
        // Mode identifiers are semitone offsets, not consecutive indices.
        let mut checked = 0;
        for (root_id, root) in PitchClass::ALL.into_iter().enumerate() {
            for (mode, mode_id) in Mode::ALL.into_iter().zip([0, 2, 4, 5, 7, 9, 11]) {
                let context = HarmonicContext::new(root, mode);
                let runtime = HarmonicRuntime::new(context).unwrap();
                let frame = TelemetryFrame::from(runtime.snapshot());
                let expected = (root_id as u8, mode_id);
                assert_eq!((frame.target_root, frame.target_mode), expected);
                assert_eq!((frame.settled_root, frame.settled_mode), expected);
                assert_eq!(
                    (frame.version, frame.voice_count, frame.reserved),
                    (1, 7, 0)
                );
                assert_eq!((frame.active_mask, frame.remaining_samples), (0, 0));
                assert_eq!(frame.progress, 1.0);
                checked += 1;
            }
        }
        assert_eq!(checked, 84);
    }

    #[test]
    fn moving_frame_preserves_distinct_contexts_clock_and_lane_order() {
        let start = HarmonicContext::new(PitchClass::C, Mode::Ionian);
        let mut runtime = HarmonicRuntime::new(start).unwrap();
        let target = HarmonicContext::new(PitchClass::D, Mode::Lydian);
        runtime.transition_to(target, 1024).unwrap();
        for _ in 0..256 {
            runtime.advance();
        }
        let snapshot = runtime.snapshot();
        let frame = TelemetryFrame::from(snapshot);
        assert_eq!((frame.settled_root, frame.settled_mode), (0, 0));
        assert_eq!((frame.target_root, frame.target_mode), (2, 5));
        assert_ne!(frame.active_mask, 0);
        assert_eq!(frame.active_mask, snapshot.active_mask);
        assert_eq!(frame.progress, 0.25);
        assert_eq!(frame.remaining_samples, 768);
        for (actual, expected) in frame.voices.iter().zip(snapshot.voices) {
            assert_eq!(actual.origin_hz, expected.origin_hz);
            assert_eq!(actual.current_hz, expected.current_hz);
            assert_eq!(actual.target_hz, expected.target_hz);
            assert_eq!(actual.cents_displacement, expected.cents_displacement);
        }
    }
}
