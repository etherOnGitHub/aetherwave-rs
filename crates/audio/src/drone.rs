use aetherwave_harmony::{
    registry::{LANE_COUNT, PitchId},
    runtime::HarmonicRuntime,
};

use crate::unison::UnisonVoice;

const OCTAVE_RATIO: f32 = 0.5;

pub struct DroneVoice {
    pitch_id: PitchId,
    voice: UnisonVoice,
    octave_ratio: f32,
    gain: f32,
    last_frequency: f32,
}

impl DroneVoice {
    pub fn new(
        pitch_id: PitchId,
        frequency: f32,
        sample_rate: f32,
        octave_ratio: f32,
        gain: f32,
    ) -> Self {
        let frequency = frequency * octave_ratio;

        Self {
            pitch_id,
            voice: UnisonVoice::from_frequency(frequency, sample_rate),
            octave_ratio,
            gain,
            last_frequency: frequency,
        }
    }

    #[inline]
    fn synchronise(&mut self, harmony: &HarmonicRuntime) {
        let frequency = harmony.frequency(self.pitch_id) as f32 * self.octave_ratio;
        if frequency != self.last_frequency {
            self.voice.set_frequency(frequency);
            self.last_frequency = frequency;
        }
    }

    #[inline]
    pub fn next_sample(&mut self, harmony: &HarmonicRuntime, time: f32) -> [f32; 2] {
        self.synchronise(harmony);
        let [left, right] = self.voice.next_sample(time);

        [left * self.gain, right * self.gain]
    }
}

pub struct Drone {
    voices: [DroneVoice; LANE_COUNT],
}

impl Drone {
    pub fn new(harmony: &HarmonicRuntime, sample_rate: f32) -> Self {
        const WEIGHTS: [f32; LANE_COUNT] = [1.0, 0.10, 0.55, 0.15, 0.80, 0.20, 0.25];

        let total_weight: f32 = WEIGHTS.iter().sum();

        let context = harmony.context();

        let mut degrees = [context.root; LANE_COUNT];

        let mut index = 0;

        for semitone in 0..12u8 {
            let pitch = context.root.transpose(semitone);

            if context.scale().contains(pitch) {
                degrees[index] = pitch;
                index += 1;
            }
        }

        let voices = std::array::from_fn(|i| {
            let pitch_id = harmony
                .resolve(degrees[i])
                .expect("Scale degree must have a pitch lane");

            let frequency = harmony.frequency(pitch_id) as f32;

            DroneVoice::new(
                pitch_id,
                frequency,
                sample_rate,
                OCTAVE_RATIO,
                WEIGHTS[i] / total_weight,
            )
        });

        Self { voices }
    }
    #[inline]
    pub fn next_sample(&mut self, harmony: &HarmonicRuntime, time: f32) -> [f32; 2] {
        let mut left = 0.0;
        let mut right = 0.0;

        for voice in &mut self.voices {
            let [voice_l, voice_r] = voice.next_sample(harmony, time);

            left += voice_l;
            right += voice_r;
        }
        [left, right]
    }
}
