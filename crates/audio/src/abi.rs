use crate::processor::AudioProcessor;
use crate::telemetry::{TELEMETRY_FRAME_BYTES, TELEMETRY_VERSION, TelemetryFrame};

use aetherwave_harmony::{context::HarmonicContext, mode::Mode, pitch::PitchClass};

use std::ptr;

const STATUS_OK: u32 = 0;
const STATUS_NULL_PROCESSOR: u32 = 1;
const STATUS_INVALID_PITCH: u32 = 2;
const STATUS_INVALID_MODE: u32 = 3;
const STATUS_INVALID_DURATION: u32 = 4;
const STATUS_TRANSITION_FAILED: u32 = 5;

const MAX_TRANSITION_SECONDS: f32 = 60.0;

#[inline]
fn decode_pitch(value: u32) -> Option<PitchClass> {
    if value < 12 {
        Some(PitchClass::from_index(value as u8))
    } else {
        None
    }
}

#[inline]
fn decode_mode(value: u32) -> Option<Mode> {
    match value {
        0 => Some(Mode::Ionian),
        2 => Some(Mode::Dorian),
        4 => Some(Mode::Phrygian),
        5 => Some(Mode::Lydian),
        7 => Some(Mode::Mixolydian),
        9 => Some(Mode::Aeolian),
        11 => Some(Mode::Locrian),
        _ => None,
    }
}

#[inline]
fn valid_duration(seconds: f32) -> bool {
    (0.0..=MAX_TRANSITION_SECONDS).contains(&seconds)
}

#[unsafe(no_mangle)]
pub extern "C" fn audio_create(sample_rate: f32) -> *mut AudioProcessor {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return ptr::null_mut();
    }

    let processor = Box::new(AudioProcessor::new(sample_rate));

    Box::into_raw(processor)
}

#[unsafe(no_mangle)]
pub extern "C" fn audio_create_seeded(sample_rate: f32, seed: u64) -> *mut AudioProcessor {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return ptr::null_mut();
    }

    let processor = Box::new(AudioProcessor::seeded(sample_rate, seed));

    Box::into_raw(processor)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_destroy(processor: *mut AudioProcessor) {
    if !processor.is_null() {
        unsafe {
            drop(Box::from_raw(processor));
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_hover(processor: *mut AudioProcessor, group: u32, element: u32) {
    if let Some(processor) = unsafe { processor.as_mut() } {
        processor.hover_element(group as usize, element as usize);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_expression(
    processor: *mut AudioProcessor,
    x: f32,
    y: f32,
    scroll: f32,
) {
    if let Some(processor) = unsafe { processor.as_mut() } {
        processor.expression(x, y, scroll);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_play_element(
    processor: *mut AudioProcessor,
    group: u32,
    element: u32,
) {
    if let Some(processor) = unsafe { processor.as_mut() } {
        processor.play_element(group as usize, element as usize);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_set_gain(processor: *mut AudioProcessor, gain: f32) {
    if let Some(processor) = unsafe { processor.as_mut() } {
        processor.set_gain(gain);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_start_conductor(processor: *mut AudioProcessor, seed: u64) -> u32 {
    let Some(processor) = (unsafe { processor.as_mut() }) else {
        return STATUS_NULL_PROCESSOR;
    };

    match processor.start_conductor(seed) {
        Ok(()) => STATUS_OK,
        Err(_) => STATUS_TRANSITION_FAILED,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_stop_conductor(processor: *mut AudioProcessor) -> u32 {
    let Some(processor) = (unsafe { processor.as_mut() }) else {
        return STATUS_NULL_PROCESSOR;
    };
    processor.stop_conductor();

    STATUS_OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_process(processor: *mut AudioProcessor, frames: u32) -> u32 {
    let Some(processor) = (unsafe { processor.as_mut() }) else {
        return 0;
    };

    u32::from(processor.process(frames as usize))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_output_ptr(
    processor: *const AudioProcessor,
    channel: u32,
) -> *const f32 {
    let Some(processor) = (unsafe { processor.as_ref() }) else {
        return ptr::null();
    };

    processor.output_ptr(channel)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_telemetry_ptr(
    processor: *mut AudioProcessor,
) -> *const TelemetryFrame {
    let Some(processor) = (unsafe { processor.as_mut() }) else {
        return ptr::null();
    };

    processor.capture_telemetry()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_instrument_ptr(processor: *mut AudioProcessor) -> *const u8 {
    unsafe { processor.as_mut() }.map_or(ptr::null(), AudioProcessor::capture_instrument)
}

#[unsafe(no_mangle)]
pub extern "C" fn audio_telemetry_size() -> u32 {
    TELEMETRY_FRAME_BYTES as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn audio_telemetry_version() -> u32 {
    u32::from(TELEMETRY_VERSION)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_set_context(
    processor: *mut AudioProcessor,
    root: u32,
    mode: u32,
    seconds: f32,
) -> u32 {
    let Some(processor) = (unsafe { processor.as_mut() }) else {
        return STATUS_NULL_PROCESSOR;
    };

    let Some(root) = decode_pitch(root) else {
        return STATUS_INVALID_PITCH;
    };

    let Some(mode) = decode_mode(mode) else {
        return STATUS_INVALID_MODE;
    };

    if !valid_duration(seconds) {
        return STATUS_INVALID_DURATION;
    }

    let target = HarmonicContext::new(root, mode);

    match processor.transition_seconds(target, seconds) {
        Ok(()) => STATUS_OK,
        Err(_) => STATUS_TRANSITION_FAILED,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_next_fifth(processor: *mut AudioProcessor, seconds: f32) -> u32 {
    let Some(processor) = (unsafe { processor.as_mut() }) else {
        return STATUS_NULL_PROCESSOR;
    };

    if !valid_duration(seconds) {
        return STATUS_INVALID_DURATION;
    }

    match processor.next_fifth(seconds) {
        Ok(()) => STATUS_OK,
        Err(_) => STATUS_TRANSITION_FAILED,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_previous_fifth(processor: *mut AudioProcessor, seconds: f32) -> u32 {
    let Some(processor) = (unsafe { processor.as_mut() }) else {
        return STATUS_NULL_PROCESSOR;
    };

    if !valid_duration(seconds) {
        return STATUS_INVALID_DURATION;
    }

    match processor.previous_fifth(seconds) {
        Ok(()) => STATUS_OK,
        Err(_) => STATUS_TRANSITION_FAILED,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_set_root(
    processor: *mut AudioProcessor,
    root: u32,
    seconds: f32,
) -> u32 {
    let Some(processor) = (unsafe { processor.as_mut() }) else {
        return STATUS_NULL_PROCESSOR;
    };
    let Some(root) = decode_pitch(root) else {
        return STATUS_INVALID_PITCH;
    };
    if !valid_duration(seconds) {
        return STATUS_INVALID_DURATION;
    }

    // Keep the live target mode, even if the conductor started a glide since the last UI frame.
    let target = HarmonicContext::new(root, processor.harmony().context().mode);
    match processor.transition_seconds(target, seconds) {
        Ok(()) => STATUS_OK,
        Err(_) => STATUS_TRANSITION_FAILED,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_set_mode(
    processor: *mut AudioProcessor,
    mode: u32,
    seconds: f32,
) -> u32 {
    let Some(processor) = (unsafe { processor.as_mut() }) else {
        return STATUS_NULL_PROCESSOR;
    };

    let Some(mode) = decode_mode(mode) else {
        return STATUS_INVALID_MODE;
    };

    if !valid_duration(seconds) {
        return STATUS_INVALID_DURATION;
    }

    match processor.set_mode(mode, seconds) {
        Ok(()) => STATUS_OK,
        Err(_) => STATUS_TRANSITION_FAILED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: f32 = 48_000.0;

    // Automatically release the processor even if a test panics.
    struct TestProcessor(*mut AudioProcessor);

    impl TestProcessor {
        // Copy each frame before the next mutable processor call.
        fn capture(&self) -> (usize, TelemetryFrame) {
            let frame = unsafe { audio_telemetry_ptr(self.0) };
            assert!(!frame.is_null() && frame.is_aligned());
            (frame as usize, unsafe { *frame })
        }

        fn new() -> Self {
            let processor = audio_create(SAMPLE_RATE);

            assert!(!processor.is_null());

            Self(processor)
        }
    }

    impl Drop for TestProcessor {
        fn drop(&mut self) {
            unsafe {
                audio_destroy(self.0);
            }
        }
    }

    #[test]
    fn telemetry_contract_and_initial_context() {
        assert_eq!(audio_telemetry_version(), 1);
        assert_eq!(audio_telemetry_size(), 128);
        assert!(unsafe { audio_telemetry_ptr(ptr::null_mut()) }.is_null());
        let (_, frame) = TestProcessor::new().capture();
        assert_eq!((frame.target_root, frame.target_mode), (0, 0));
        assert_eq!((frame.settled_root, frame.settled_mode), (0, 0));
        assert_eq!((frame.active_mask, frame.remaining_samples), (0, 0));
        assert_eq!(frame.progress, 1.0);
    }

    #[test]
    fn telemetry_buffers_are_stable_and_isolated_across_interruptions() {
        let a = TestProcessor::new();
        let b = TestProcessor::new();
        let (address, initial) = a.capture();
        assert_ne!(address, b.capture().0);
        unsafe {
            assert_eq!(audio_next_fifth(a.0, 0.01), STATUS_OK);
            assert_eq!(audio_process(a.0, 240), 1);
        }
        let (mid_address, mid) = a.capture();
        assert_eq!(address, mid_address);
        assert_eq!((mid.target_root, mid.settled_root), (7, 0));
        assert_eq!((mid.progress, mid.remaining_samples), (0.5, 240));
        unsafe {
            assert_eq!(audio_next_fifth(a.0, 0.02), STATUS_OK);
        }
        let (new_address, next) = a.capture();
        assert_eq!(address, new_address);
        assert_eq!((next.target_root, next.settled_root), (2, 0));
        assert_eq!((next.progress, next.remaining_samples), (0.0, 960));
        for (before, after) in mid.voices.iter().zip(next.voices) {
            assert_eq!(before.current_hz, after.current_hz);
        }
        assert_eq!(b.capture().1, initial);
    }

    #[test]
    fn telemetry_preserves_every_stereo_sample() {
        let observed = TestProcessor::new();
        let control = TestProcessor::new();
        let mut audible = [false; 2];
        // Read only the 128 frames written successfully by each live processor.
        unsafe {
            for p in [observed.0, control.0] {
                audio_set_gain(p, 0.1);
            }
            for block in 0..64 {
                for p in [observed.0, control.0] {
                    if block == 4 || block == 12 {
                        assert_eq!(audio_next_fifth(p, 0.05), STATUS_OK);
                    }
                    assert_eq!(audio_process(p, 128), 1);
                }
                observed.capture();
                for (channel, active) in audible.iter_mut().enumerate() {
                    let a = audio_output_ptr(observed.0, channel as u32);
                    let b = audio_output_ptr(control.0, channel as u32);
                    assert!(!a.is_null() && !b.is_null());
                    for i in 0..128 {
                        let sample = *a.add(i);
                        assert!(sample.is_finite());
                        *active |= sample != 0.0;
                        assert_eq!(sample.to_bits(), (*b.add(i)).to_bits());
                    }
                }
            }
        }
        assert_eq!(audible, [true, true]);
    }

    #[test]
    fn invalid_sample_rates_are_rejected() {
        for sample_rate in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(audio_create(sample_rate).is_null());
            assert!(audio_create_seeded(sample_rate, 42).is_null());
        }
    }

    #[test]
    fn seeded_abi_preserves_the_full_session_seed() {
        // Compare the exported constructor with the native opening before playback.
        for seed in [0, 42, 1_u64 << 63, u64::MAX] {
            let p = TestProcessor(audio_create_seeded(SAMPLE_RATE, seed));
            assert!(!p.0.is_null());
            let expected = AudioProcessor::seeded(SAMPLE_RATE, seed);
            // The test wrapper owns this allocation until it drops.
            let actual = unsafe { &*p.0 };
            assert_eq!(actual.harmony().context(), expected.harmony().context());
        }
    }

    #[test]
    fn pitch_decoding_validates_domain() {
        for value in 0..12 {
            assert!(decode_pitch(value).is_some());
        }

        assert!(decode_pitch(12).is_none());
        assert!(decode_pitch(u32::MAX).is_none());
    }

    #[test]
    fn mode_decoding_validates_discriminants() {
        for value in [0, 2, 4, 5, 7, 9, 11] {
            assert!(decode_mode(value).is_some());
        }

        for value in [1, 3, 6, 8, 10, 12, u32::MAX] {
            assert!(decode_mode(value).is_none());
        }
    }

    #[test]
    fn duration_validation_rejects_invalid_values() {
        assert!(valid_duration(0.0));
        assert!(valid_duration(4.0));
        assert!(valid_duration(MAX_TRANSITION_SECONDS));

        for seconds in [-1.0, f32::NAN, f32::INFINITY, MAX_TRANSITION_SECONDS + 1.0] {
            assert!(!valid_duration(seconds));
        }
    }

    #[test]
    fn null_processor_is_rejected() {
        let status = unsafe { audio_set_context(ptr::null_mut(), 0, 0, 4.0) };

        assert_eq!(status, STATUS_NULL_PROCESSOR);
    }

    #[test]
    fn valid_context_command_updates_harmony() {
        let processor = TestProcessor::new();

        let status = unsafe { audio_set_context(processor.0, 2, 0, 4.0) };

        assert_eq!(status, STATUS_OK);

        let context = unsafe { (*processor.0).harmony().context() };

        assert_eq!(context, HarmonicContext::new(PitchClass::D, Mode::Ionian,));
    }

    #[test]
    fn invalid_commands_do_not_mutate_context() {
        let processor = TestProcessor::new();

        let before = unsafe { (*processor.0).harmony().context() };

        unsafe {
            assert_eq!(
                audio_set_context(processor.0, 12, 0, 4.0),
                STATUS_INVALID_PITCH,
            );

            assert_eq!(
                audio_set_context(processor.0, 2, 1, 4.0),
                STATUS_INVALID_MODE,
            );

            assert_eq!(
                audio_set_context(processor.0, 2, 0, -1.0),
                STATUS_INVALID_DURATION,
            );
        }

        let after = unsafe { (*processor.0).harmony().context() };

        assert_eq!(before, after);
    }

    #[test]
    fn fifth_navigation_uses_authoritative_context() {
        let processor = TestProcessor::new();

        unsafe {
            assert_eq!(audio_next_fifth(processor.0, 4.0), STATUS_OK,);

            assert_eq!(audio_next_fifth(processor.0, 4.0), STATUS_OK,);

            // C -> G -> D, even before either glide settles.
            assert_eq!((*processor.0).harmony().context().root, PitchClass::D,);

            assert_eq!(audio_previous_fifth(processor.0, 4.0), STATUS_OK,);

            assert_eq!((*processor.0).harmony().context().root, PitchClass::G,);
        }
    }

    #[test]
    fn mode_command_preserves_root() {
        let processor = TestProcessor::new();

        unsafe {
            assert_eq!(audio_set_mode(processor.0, 2, 4.0), STATUS_OK,);

            assert_eq!(
                (*processor.0).harmony().context(),
                HarmonicContext::new(PitchClass::C, Mode::Dorian,),
            );
        }
    }

    #[test]
    fn transition_advances_through_abi_processing() {
        let processor = TestProcessor::new();

        unsafe {
            assert_eq!(audio_next_fifth(processor.0, 0.01), STATUS_OK,);

            assert_eq!(audio_process(processor.0, 479), 1,);

            assert!((*processor.0).harmony().is_transitioning());

            assert_eq!(audio_process(processor.0, 1), 1,);

            assert!(!(*processor.0).harmony().is_transitioning());
        }
    }

    #[test]
    fn output_buffers_remain_stable() {
        let processor = TestProcessor::new();

        unsafe {
            let left = audio_output_ptr(processor.0, 0);
            let right = audio_output_ptr(processor.0, 1);

            assert!(!left.is_null());
            assert!(!right.is_null());
            assert_ne!(left, right);

            assert_eq!(audio_process(processor.0, 128), 1);

            assert_eq!(audio_output_ptr(processor.0, 0), left,);

            assert_eq!(audio_output_ptr(processor.0, 1), right,);
        }
    }
}
