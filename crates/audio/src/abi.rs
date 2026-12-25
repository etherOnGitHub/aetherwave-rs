use crate::processor::AudioProcessor;
use std::ptr;

#[unsafe(no_mangle)]
pub extern "C" fn audio_create(sample_rate: f32) -> *mut AudioProcessor {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return ptr::null_mut();
    }

    let processor = Box::new(AudioProcessor::new(sample_rate));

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
pub unsafe extern "C" fn audio_set_gain(processor: *mut AudioProcessor, gain: f32) {
    if let Some(processor) = unsafe { processor.as_mut() } {
        processor.set_gain(gain);
    }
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
