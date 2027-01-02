use aetherwave_harmony::{
    context::HarmonicContext,
    mode::Mode,
    pitch::PitchClass,
    registry::LANE_COUNT,
    snapshot::{HarmonicSnapshot, VoiceSnapshot},
    trajectory::{MAX_FREQUENCY_HZ, MIN_FREQUENCY_HZ},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Instrument {
    pub mask: u8,
    pub harmonics: u8,
    pub fractional: u8,
    pub lanes: [[f32; 3]; LANE_COUNT],
}

impl Instrument {
    // The shared scale still moves when a drone lane has no voice.
    pub fn active_lane(&self, index: usize) -> Option<[f32; 3]> {
        let lane = self.lanes.get(index)?;
        (self.mask & (1 << index) != 0).then_some(*lane)
    }

    pub fn decode(bytes: &[u8; 88]) -> Option<Self> {
        let [version, mask, harmonics, fractional] = bytes[..4].try_into().ok()?;
        if version != 1
            || mask >= 128
            || !(1..=128).contains(&(u16::from(harmonics) + u16::from(fractional)))
        {
            return None;
        }
        let mut lanes = [[0.; 3]; LANE_COUNT];
        for (i, (lane, chunk)) in lanes
            .iter_mut()
            .zip(bytes[4..].as_chunks::<12>().0)
            .enumerate()
        {
            for (value, data) in lane.iter_mut().zip(chunk.as_chunks::<4>().0) {
                *value = f32::from_le_bytes(*data);
                if !value.is_finite() {
                    return None;
                }
            }
            if mask & (1 << i) != 0 && (lane[0] <= 0. || !(0.0..=1.0).contains(&lane[2])) {
                return None;
            }
        }
        Some(Self {
            mask,
            harmonics,
            fractional,
            lanes,
        })
    }
}

#[test]
fn disabled_lane_does_not_hide_later_voices() {
    let instrument = Instrument {
        mask: 0b101,
        harmonics: 1,
        fractional: 0,
        lanes: [[440., 0., 0.5]; LANE_COUNT],
    };
    assert!(instrument.active_lane(0).is_some());
    assert_eq!(instrument.active_lane(1), None);
    assert!(instrument.active_lane(2).is_some());
}

#[test]
fn instrument_validates_dimensions_and_frequencies() {
    let mut frame = [0; 88];
    frame[..4].copy_from_slice(&[1, 1, 126, 2]);
    frame[4..8].copy_from_slice(&220f32.to_le_bytes());
    assert_eq!(Instrument::decode(&frame).unwrap().lanes[0][0], 220.);
    frame[2] = 127;
    assert!(Instrument::decode(&frame).is_none());
    frame[2] = 4;
    frame[4..8].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(Instrument::decode(&frame).is_none());
}

const TELEMETRY_VERSION: u8 = 1;
pub(crate) const TELEMETRY_FRAME_BYTES: usize = 128;
const HEADER_BYTES: usize = 16;
const VOICE_BYTES: usize = 16;

const _: () = {
    assert!(HEADER_BYTES + VOICE_BYTES * LANE_COUNT == TELEMETRY_FRAME_BYTES);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TelemetryError {
    InvalidLength,
    UnsupportedVersion,
    InvalidVoiceCount,
    InvalidMask,
    InvalidPitch,
    InvalidMode,
    InvalidProgress,
    InvalidFrequency,
    InvalidDisplacement,
}

fn decode_pitch(value: u8) -> Result<PitchClass, TelemetryError> {
    PitchClass::ALL
        .get(usize::from(value))
        .copied()
        .ok_or(TelemetryError::InvalidPitch)
}

fn decode_mode(value: u8) -> Result<Mode, TelemetryError> {
    Mode::ALL
        .into_iter()
        .find(|mode| *mode as u8 == value)
        .ok_or(TelemetryError::InvalidMode)
}

#[inline]
fn read_f32(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

#[inline]
fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn decode_voice(bytes: &[u8]) -> Result<VoiceSnapshot, TelemetryError> {
    if bytes.len() != VOICE_BYTES {
        return Err(TelemetryError::InvalidLength);
    }

    let origin_hz = read_f32(bytes, 0);
    let current_hz = read_f32(bytes, 4);
    let target_hz = read_f32(bytes, 8);
    let cents_displacement = read_f32(bytes, 12);
    let valid_range = MIN_FREQUENCY_HZ as f32..=MAX_FREQUENCY_HZ as f32;

    for frequency in [origin_hz, current_hz, target_hz] {
        if !valid_range.contains(&frequency) {
            return Err(TelemetryError::InvalidFrequency);
        }
    }

    if !cents_displacement.is_finite() {
        return Err(TelemetryError::InvalidDisplacement);
    }

    Ok(VoiceSnapshot {
        origin_hz,
        current_hz,
        target_hz,
        cents_displacement,
    })
}

pub(crate) fn decode_telemetry(bytes: &[u8]) -> Result<HarmonicSnapshot, TelemetryError> {
    if bytes.len() != TELEMETRY_FRAME_BYTES {
        return Err(TelemetryError::InvalidLength);
    }
    if bytes[0] != TELEMETRY_VERSION {
        return Err(TelemetryError::UnsupportedVersion);
    }

    if usize::from(bytes[1]) != LANE_COUNT {
        return Err(TelemetryError::InvalidVoiceCount);
    }

    let active_mask = bytes[2];

    let valid_mask = (1_u8 << LANE_COUNT) - 1;

    if active_mask & !valid_mask != 0 {
        return Err(TelemetryError::InvalidMask);
    }

    let target_context = HarmonicContext::new(decode_pitch(bytes[3])?, decode_mode(bytes[4])?);

    let settled_context = HarmonicContext::new(decode_pitch(bytes[5])?, decode_mode(bytes[6])?);

    let progress = read_f32(bytes, 8);
    let remaining_samples = read_u32(bytes, 12);

    if !(0.0..=1.0).contains(&progress) {
        return Err(TelemetryError::InvalidProgress);
    }

    let mut voices = [VoiceSnapshot {
        origin_hz: 0.0,
        current_hz: 0.0,
        target_hz: 0.0,
        cents_displacement: 0.0,
    }; LANE_COUNT];

    for (voice, chunk) in voices
        .iter_mut()
        .zip(bytes[HEADER_BYTES..].as_chunks::<VOICE_BYTES>().0.iter())
    {
        *voice = decode_voice(chunk)?;
    }

    Ok(HarmonicSnapshot {
        target_context,
        settled_context,
        voices,
        active_mask,
        progress,
        remaining_samples,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Release WASM v1 fixture: 24,000 samples into a one-second C to G glide at 48 kHz.
    const FRAME: [u8; 128] = [
        1, 7, 8, 7, 0, 0, 0, 0, 0, 0, 0, 63, 192, 93, 0, 0, 19, 208, 130, 67, 19, 208, 130, 67, 19,
        208, 130, 67, 0, 0, 0, 0, 23, 213, 146, 67, 23, 213, 146, 67, 23, 213, 146, 67, 0, 0, 0, 0,
        84, 208, 164, 67, 84, 208, 164, 67, 84, 208, 164, 67, 0, 0, 0, 0, 55, 157, 174, 67, 15,
        187, 179, 67, 73, 255, 184, 67, 0, 0, 72, 66, 106, 255, 195, 67, 106, 255, 195, 67, 106,
        255, 195, 67, 0, 0, 0, 0, 0, 0, 220, 67, 0, 0, 220, 67, 0, 0, 220, 67, 0, 0, 0, 0, 16, 241,
        246, 67, 16, 241, 246, 67, 16, 241, 246, 67, 0, 0, 0, 0,
    ];

    #[test]
    fn decodes_release_wasm_frame() {
        let s = decode_telemetry(&FRAME).unwrap();
        assert_eq!(
            s.target_context,
            HarmonicContext::new(PitchClass::G, Mode::Ionian)
        );
        assert_eq!(
            s.settled_context,
            HarmonicContext::new(PitchClass::C, Mode::Ionian)
        );
        assert_eq!((s.progress, s.remaining_samples), (0.5, 24_000));
        assert_eq!(s.active_mask, 8);
        let f = s.voices[3];
        assert!((f.origin_hz - 349.23).abs() < 0.01);
        assert!((f.current_hz - 359.46).abs() < 0.01);
        assert!((f.target_hz - 369.99).abs() < 0.01);
        assert_eq!(f.cents_displacement, 50.0);
        assert_eq!(s.voices[5].current_hz, 440.0);
    }

    #[test]
    fn rejects_every_truncation_and_trailing_bytes() {
        for length in 0..FRAME.len() {
            assert_eq!(
                decode_telemetry(&FRAME[..length]),
                Err(TelemetryError::InvalidLength)
            );
        }
        let mut extra = FRAME.to_vec();
        extra.push(0);
        assert_eq!(decode_telemetry(&extra), Err(TelemetryError::InvalidLength));
    }

    #[test]
    fn rejects_malformed_headers() {
        use TelemetryError::*;
        for (offset, value, error) in [
            (0, 2, UnsupportedVersion),
            (1, 8, InvalidVoiceCount),
            (2, 128, InvalidMask),
            (3, 12, InvalidPitch),
            (4, 1, InvalidMode),
            (5, 255, InvalidPitch),
            (6, 3, InvalidMode),
        ] {
            let mut data = FRAME;
            data[offset] = value;
            assert_eq!(decode_telemetry(&data), Err(error));
        }
    }

    #[test]
    fn rejects_invalid_numbers_in_every_lane() {
        use TelemetryError::*;
        let reject = |offset: usize, value: f32, error| {
            let mut data = FRAME;
            data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert_eq!(decode_telemetry(&data), Err(error));
        };
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            reject(8, value, InvalidProgress);
            for lane in 0..7 {
                let start = 16 + 16 * lane;
                reject(start + 12, value, InvalidDisplacement);
                for field in [0, 4, 8] {
                    reject(start + field, value, InvalidFrequency);
                }
            }
        }
        reject(8, -0.1, InvalidProgress);
        reject(8, 1.1, InvalidProgress);
        reject(16, 0.0, InvalidFrequency);
        reject(120, 20_001.0, InvalidFrequency);
    }
}
