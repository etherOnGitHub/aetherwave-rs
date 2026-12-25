use aetherwave_harmony::{
    registry::{LANE_COUNT, PitchId},
    runtime::HarmonicRuntime,
};

use crate::{
    VoicePool,
    unison::UnisonVoice,
    voice::{Drift, at_time, drift},
};

const OCTAVE_RATIO: f32 = 0.5;

pub struct DroneVoice {
    pitch_id: PitchId,
    voice: UnisonVoice,
    octave_ratio: f32,
    gain: f32,
    last_frequency: f32,
}

impl DroneVoice {
    /// Join either a settled lane or an in-flight glide at its audible pitch.
    pub fn follow(
        harmony: &HarmonicRuntime,
        pitch_id: PitchId,
        sample_rate: f32,
        octave_ratio: f32,
        gain: f32,
    ) -> Self {
        Self::new(
            pitch_id,
            harmony.frequency(pitch_id) as f32,
            sample_rate,
            octave_ratio,
            gain,
        )
    }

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
        self.render(harmony, &at_time(time))
    }

    #[inline]
    fn render(&mut self, harmony: &HarmonicRuntime, motion: &Drift) -> [f32; 2] {
        self.synchronise(harmony);
        let [left, right] = self.voice.render(motion);

        [left * self.gain, right * self.gain]
    }
}

pub struct Drone {
    voices: VoicePool<DroneVoice, LANE_COUNT>,
    motion: Drift,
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

        let mut voices = VoicePool::default();
        for i in 0..LANE_COUNT {
            let pitch_id = harmony
                .resolve(degrees[i])
                .expect("Scale degree must have a pitch lane");

            let voice = DroneVoice::follow(
                harmony,
                pitch_id,
                sample_rate,
                OCTAVE_RATIO,
                WEIGHTS[i] / total_weight,
            );
            // The processor's master fade handles the initial attack.
            voices.start(voice, 0).expect("one slot per lane");
        }
        Self {
            voices,
            motion: drift(sample_rate),
        }
    }

    #[inline]
    pub fn next_sample(&mut self, harmony: &HarmonicRuntime, time: f32) -> [f32; 2] {
        let motion = at_time(time);
        self.voices.mix(|v| v.render(harmony, &motion))
    }

    /// Advance the shared spectral motion exactly once per stereo frame.
    #[inline]
    pub fn render(&mut self, harmony: &HarmonicRuntime) -> [f32; 2] {
        let frame = self.voices.mix(|voice| voice.render(harmony, &self.motion));
        for m in &mut self.motion {
            m.advance();
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aetherwave_harmony::{context::HarmonicContext, mode::Mode, pitch::PitchClass};

    #[test]
    fn joins_an_interrupted_glide_and_tracks_the_final_sample() {
        let c = HarmonicContext::new(PitchClass::C, Mode::Ionian);
        let mut h = HarmonicRuntime::new(c).unwrap();
        h.transition_to(c.fifth(), 100).unwrap();
        for _ in 0..50 {
            h.advance();
        }
        let moving = h.resolve(PitchClass::Fs).unwrap();
        let stable = h.resolve(PitchClass::G).unwrap();
        assert!(!h.is_moving(stable));
        let mut v = DroneVoice::follow(&h, moving, 48000., 0.5, 1.);
        assert_eq!(v.last_frequency, h.frequency(moving) as f32 * 0.5);
        h.transition_to(c, 100).unwrap();
        let motion = drift(48000.);
        for _ in 0..=100 {
            v.render(&h, &motion);
            assert_eq!(v.last_frequency, h.frequency(moving) as f32 * 0.5);
            h.advance();
        }
        assert!(!h.is_moving(moving));
    }
}
