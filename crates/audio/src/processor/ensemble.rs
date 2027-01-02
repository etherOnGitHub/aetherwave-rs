//! A session's playable elements. All allocation happens before audio starts.
use super::{AudioProcessor, HarmonicRuntime, SplitMix64};
use crate::{
    fx::StereoReverb,
    instrument::GeneratedInstrument,
    voice::{Profile, SpectralVoice},
};
use aetherwave_dsp::Modulation;
use aetherwave_harmony::registry::{LANE_COUNT, PitchId};

const INSTRUMENTS: usize = 5;
const GROUPS: usize = 12;
const VOICES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Gesture {
    Strike,
    Arpeggio,
    Flutter,
    Slide,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Binding {
    instrument: usize,
    gesture: Gesture,
    root: usize,
    stride: usize,
    interval: u32,
}

struct Note {
    from: PitchId,
    to: PitchId,
    age: u32,
    length: u32,
    slide: u32,
    flutter: bool,
    gain: f32,
    pan: f32,
}

struct Slot {
    oscillator: SpectralVoice,
    note: Option<Note>,
    hz: f32,
}

struct Instrument {
    send: f32,
    slots: Box<[Slot]>,
    motion: Box<[Modulation]>,
    octave: f32,
    decay: u32,
}

impl Instrument {
    fn new(seed: u64, rate: f32, bell: bool) -> Self {
        // Reuse the drone's spectral generator. Limit partials per interaction
        // voice so sweeping across multiple elements has a predictable cost.
        let (h, mut f) = GeneratedInstrument::seeded(seed).into_playback();
        let mut rng = SplitMix64::new(seed ^ 0x5449_4d42_5245);
        // Bring the inharmonic overtones forward on bell patches only.
        if bell {
            for partial in f.iter_mut().take(10) {
                partial.amplitude *= 1.8;
            }
        }
        let harmonics = &h[..h.len().min(if bell { 4 } else { 12 })];
        let fractional = &f[..f.len().min(if bell { 10 } else { 2 })];
        let profile = Profile::prepare(rate, harmonics, fractional).expect("generated spectrum");
        let slots = (0..VOICES)
            .map(|_| Slot {
                oscillator: SpectralVoice::prepared(440., rate, 0., 0., profile.clone()),
                note: None,
                hz: 440.,
            })
            .collect();
        Self {
            // Independent random stream keeps existing timbres and gestures stable.
            send: 0.06 + 0.12 * SplitMix64::new(seed ^ 0x524f_4f4d).next_f32(),
            slots,
            motion: profile.motion.clone(),
            octave: if rng.next_u64() & 1 == 0 { 1. } else { 2. },
            decay: (rate
                * if bell {
                    1.4 + rng.next_f32() * 1.2
                } else {
                    0.24 + rng.next_f32() * 0.42
                }) as u32,
        }
    }
}

const MAX_NOTES: usize = 9;

#[derive(Debug, PartialEq)]
struct Sequence {
    degrees: [usize; MAX_NOTES],
    gaps: [u32; MAX_NOTES - 1],
    length: usize,
    next: usize,
    wait: u32,
}

impl Sequence {
    fn new(seed: u64, take: u64, root: usize, rate: f32) -> Self {
        // Each element keeps its own phrase. Only the performance timing
        // changes on replay, without advancing the drone or conductor RNG.
        let mut pattern = SplitMix64::new(seed);
        let mut timing =
            SplitMix64::new(seed ^ take.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5449_4d45);
        let length = 3 + (pattern.next_u64() % 7) as usize;
        let shape = pattern.next_u64() % 4;
        let mut direction = if pattern.next_u64() & 1 == 0 { 1 } else { -1 };
        let stride = 1 + (pattern.next_u64() % 3) as i32;
        // Preserve existing seeded pitch walks after removing the two rhythm draws.
        pattern.next_f32();
        pattern.next_f32();
        let mut degrees = [root; MAX_NOTES];
        let mut gaps = [0; MAX_NOTES - 1];
        for i in 1..length {
            // Straight runs, turning figures, broken chords and free walks.
            if (shape == 1 && i == length.div_ceil(2))
                || (shape == 3 && pattern.next_u64() % 3 == 0)
            {
                direction = -direction;
            }
            let step = match shape {
                2 if i % 2 == 0 => -1,
                2 => 3,
                3 => 1 + (pattern.next_u64() % 3) as i32,
                _ => stride,
            };
            degrees[i] =
                (degrees[i - 1] as i32 + direction * step).rem_euclid(LANE_COUNT as i32) as usize;
            // Independent uniform gaps in seconds, unrelated to step or phrase position.
            gaps[i - 1] = (rate * (0.05 + 0.15 * timing.next_f32())).round().max(1.) as u32;
        }
        // The first render call also renders the attack at sample zero.
        Self {
            degrees,
            gaps,
            length,
            next: 1,
            wait: gaps[0] + 1,
        }
    }
}

struct Hover {
    group: usize,
    element: usize,
    wait: u32,
}

pub(super) struct Ensemble {
    room: StereoReverb,
    tail: u32,
    hover: Option<Hover>,
    // Stereo balance, level and brightness are smoothed at audio rate.
    expression: [f32; 3],
    target: [f32; 3],
    filtered: [f32; 2],
    instruments: [Instrument; INSTRUMENTS],
    bindings: [Binding; GROUPS],
    sequences: [Option<Sequence>; GROUPS],
    phrase_seed: u64,
    takes: [u64; GROUPS],
    rate: f32,
    active: bool,
}

impl AudioProcessor {
    pub fn play_element(&mut self, group: usize, element: usize) {
        if self.target_gain <= 0. || group >= GROUPS || element > 127 {
            return;
        }
        self.ensemble.trigger(&self.harmony, group, element);
    }

    pub fn hover_element(&mut self, group: usize, element: usize) {
        if let Some(old) = self.ensemble.hover.take() {
            // Release naturally, but do not queue any more attacks.
            self.ensemble.sequences[old.group] = None;
        }
        if self.target_gain <= 0. || group >= GROUPS || element > 127 {
            return;
        }
        let wait = self.ensemble.trigger(&self.harmony, group, element);
        self.ensemble.hover = Some(Hover {
            group,
            element,
            wait,
        });
    }

    pub fn expression(&mut self, x: f32, y: f32, scroll: f32) {
        if self.target_gain > 0. && [x, y, scroll].iter().all(|v| (0.0..=1.).contains(v)) {
            // Keep both channels audible, even at the edges.
            self.ensemble.target = [0.8 * (x - 0.5), 1. - y * 0.65, 1. - scroll * 0.88];
        }
    }
}

impl Ensemble {
    fn trigger(&mut self, harmony: &HarmonicRuntime, group: usize, element: usize) -> u32 {
        let b = self.bindings[group];
        let degree = (b.root + element * b.stride) % LANE_COUNT;
        let mut wait = self.instruments[b.instrument].decay / 2;
        // Replace the group's pending pattern, never stack unlimited timers.
        if b.gesture == Gesture::Arpeggio {
            let seed = self.phrase_seed ^ ((group as u64) << 32) ^ element as u64;
            let take = &mut self.takes[group];
            let sequence = Sequence::new(seed, *take, degree, self.rate);
            // The gap across a loop boundary is just as random as the others.
            let mut rng = SplitMix64::new(seed ^ take.rotate_left(23) ^ 0x4741_5053);
            wait = sequence.gaps.iter().sum::<u32>()
                + (self.rate * (0.05 + rng.next_f32() * 0.15)) as u32;
            *take = take.wrapping_add(1);
            self.sequences[group] = Some(sequence);
        } else if b.gesture == Gesture::Flutter {
            wait = b.interval;
        } else if b.gesture == Gesture::Slide {
            wait = b.interval * 3;
        }
        self.play(harmony, b, degree);
        wait.max(1)
    }
}

impl Ensemble {
    pub(super) fn new(seed: u64, rate: f32) -> Self {
        // Separate streams leave the conductor and drone unchanged for a seed.
        let mut profiles = SplitMix64::new(seed ^ 0x454e_5345_4d42_4c45);
        let mut rng = SplitMix64::new(seed ^ 0x4249_4e44_494e_4753);
        // Two bells, a synth one-shot, a flutter FX patch and a bell or synth arp.
        let arp_bell = rng.next_u64() & 1 == 0;
        let instruments = std::array::from_fn(|i| {
            Instrument::new(profiles.next_u64(), rate, i < 2 || (i == 4 && arp_bell))
        });
        // A quarter of sessions offer one slide, away from rapid-fire controls.
        let slide_group =
            (rng.next_u64() & 3 == 0).then(|| [5, 7, 8][(rng.next_u64() % 3) as usize]);
        let mut order = [0, 1, 2, 3, 4];
        // The first five groups always expose all four preferred sounds.
        let bindings = std::array::from_fn(|i| {
            let k = i % INSTRUMENTS;
            // Reduce before converting so native and wasm32 pick the same bindings.
            let mut pick = |n: usize| (rng.next_u64() % n as u64) as usize;
            order.swap(k, k + pick(INSTRUMENTS - k));
            let instrument = order[k];
            let gesture = match instrument {
                _ if slide_group == Some(i) => Gesture::Slide,
                3 => Gesture::Flutter,
                4 => Gesture::Arpeggio,
                0 if i >= 5 => Gesture::Arpeggio,
                _ => Gesture::Strike,
            };
            Binding {
                instrument,
                gesture,
                root: pick(LANE_COUNT),
                stride: 1 + pick(3),
                interval: (rate * (0.18 + rng.next_f32() * 0.24)) as u32,
            }
        });
        Self {
            instruments,
            room: StereoReverb::with_decay(rate, 1.25),
            tail: 0,
            hover: None,
            expression: [0., 1., 1.],
            target: [0., 1., 1.],
            filtered: [0.; 2],
            bindings,
            sequences: std::array::from_fn(|_| None),
            phrase_seed: seed ^ 0x4152_5053,
            takes: [0; GROUPS],
            rate,
            active: false,
        }
    }

    pub(super) fn reset(&mut self) {
        if self.tail > 0 {
            self.room.clear();
            self.tail = 0;
        }
        self.hover = None;
        self.expression = [0., 1., 1.];
        self.target = self.expression;
        self.filtered = [0.; 2];
        if !self.active {
            return;
        }
        self.sequences.fill_with(|| None);
        for instrument in &mut self.instruments {
            for slot in &mut instrument.slots {
                slot.note = None;
            }
        }
        self.active = false;
    }

    fn play(&mut self, harmony: &HarmonicRuntime, b: Binding, degree: usize) {
        let instrument = &mut self.instruments[b.instrument];
        // Preserve sounding notes instead of abruptly stealing a busy voice.
        let Some(slot) = instrument.slots.iter_mut().find(|s| s.note.is_none()) else {
            return;
        };
        let context = harmony.context();
        let scale = context.scale();
        let lane = |n| {
            (0..12)
                .map(|i| context.root.transpose(i))
                .filter(|p| scale.contains(*p))
                .nth(n)
                .and_then(|p| harmony.resolve(p))
        };
        let Some(from) = lane(degree) else { return };
        let slide = b.gesture == Gesture::Slide;
        let to = if slide {
            lane((degree + 2) % LANE_COUNT).unwrap_or(from)
        } else {
            from
        };
        let length = match b.gesture {
            Gesture::Strike => instrument.decay,
            // Even four consecutive minimum gaps fit the four-voice pool.
            Gesture::Arpeggio => (self.rate * 0.18) as u32,
            Gesture::Flutter => b.interval * 2,
            Gesture::Slide => b.interval * 5,
        };
        slot.note = Some(Note {
            from,
            to,
            age: 0,
            length: length.max(1),
            slide: (b.interval * 2).max(1),
            flutter: b.gesture == Gesture::Flutter,
            // Compensate for removing the old 74% wet mix.
            gain: 0.14,
            pan: 0.2 + degree as f32 * 0.1,
        });
        self.active = true;
    }

    pub(super) fn sample(&mut self, harmony: &HarmonicRuntime) -> [f32; 2] {
        // Schedule repeats in samples so a stationary pointer needs no JS timer.
        if let Some(mut held) = self.hover.take() {
            if held.wait == 0 {
                held.wait = self.trigger(harmony, held.group, held.element);
            }
            held.wait -= 1;
            self.hover = Some(held);
        }
        if !self.active {
            self.filtered = [0.; 2];
            self.expression = self.target;
            if self.tail > 0 {
                self.tail -= 1;
                let wet = self.room.process([0.; 2]);
                if self.tail == 0 {
                    self.room.clear();
                }
                return wet;
            }
            return [0.; 2];
        }
        // Each arpeggio measures samples from its own trigger, with no global beat.
        for i in 0..GROUPS {
            let Some(seq) = &mut self.sequences[i] else {
                continue;
            };
            seq.wait = seq.wait.saturating_sub(1);
            if seq.wait > 0 {
                continue;
            }
            let b = self.bindings[i];
            let degree = seq.degrees[seq.next];
            seq.next += 1;
            if seq.next == seq.length {
                self.sequences[i] = None;
            } else {
                seq.wait = seq.gaps[seq.next - 1];
            }
            self.play(harmony, b, degree);
        }
        let mut dry = [0.; 2];
        let mut send = [0.; 2];
        self.active = self.sequences.iter().any(Option::is_some);
        for instrument in &mut self.instruments {
            let mut active = false;
            for slot in &mut instrument.slots {
                let Some(n) = &mut slot.note else { continue };
                active = true;
                let hz = n.frequency(harmony) * instrument.octave;
                if hz != slot.hz {
                    slot.oscillator.set_frequency(hz);
                    slot.hz = hz;
                }
                let attack = (n.age as f32 / (0.004 * self.rate)).min(1.);
                let release = 1. - n.age as f32 / n.length as f32;
                let mut s =
                    slot.oscillator.render(&instrument.motion) * n.gain * attack * release.powi(2);
                // A short stereo flutter breaks the sound into fading pulses
                // without moving its pitch or adding delayed copies.
                let mut pan = n.pan;
                if n.flutter {
                    let pulse = (std::f32::consts::TAU * 5. * release).cos();
                    s *= 0.6 + 0.4 * pulse;
                    pan = 0.5 + 0.33 * pulse;
                }
                let stereo = [s * (1. - pan), s * pan];
                for channel in 0..2 {
                    dry[channel] += stereo[channel];
                    send[channel] += stereo[channel] * instrument.send;
                }
                n.age += 1;
                if n.age >= n.length {
                    slot.note = None;
                }
            }
            if active {
                self.active = true;
                for m in &mut instrument.motion {
                    m.advance();
                }
            }
        }
        for (current, target) in self.expression.iter_mut().zip(self.target) {
            *current += (target - *current) * (100. / self.rate).min(1.);
        }
        let [pan, level, brightness] = self.expression;
        for (state, sample) in self.filtered.iter_mut().zip(dry) {
            *state += brightness * (sample - *state);
        }
        // One short, fully wet return. No attenuation of the direct attack.
        self.tail = (self.rate * 2.5) as u32;
        let left = level * (1. - pan);
        let right = level * (1. + pan);
        let wet = self.room.process([send[0] * left, send[1] * right]);
        [
            self.filtered[0] * left + wet[0],
            self.filtered[1] * right + wet[1],
        ]
    }
}

impl Note {
    fn frequency(&self, harmony: &HarmonicRuntime) -> f32 {
        // Follow both live endpoints in log pitch, including mid-slide key changes.
        let a = harmony.frequency(self.from);
        if self.from == self.to {
            return a as f32;
        }
        let b = harmony.frequency(self.to);
        if self.age >= self.slide {
            return b as f32;
        }
        let t = self.age as f64 / self.slide as f64;
        (a * (b / a).powf(t * t * (3. - 2. * t))) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aetherwave_harmony::pitch::PitchClass;

    #[test]
    fn arps_vary_length_contour_and_timing_but_replay_the_same_notes() {
        let mut lengths = [false; MAX_NOTES + 1];
        let mut steps = [false; LANE_COUNT];
        let mut shorter_first = 0;
        for seed in 0..128 {
            let a = Sequence::new(seed, 0, 4, 48000.);
            let b = Sequence::new(seed, 1, 4, 48000.);
            assert_eq!(a, Sequence::new(seed, 0, 4, 48000.));
            assert_eq!(a.degrees, b.degrees);
            assert_eq!(a.length, b.length);
            assert_ne!(a.gaps, b.gaps);
            assert!(
                a.gaps[..a.length - 1]
                    .iter()
                    .all(|gap| (2400..=9600).contains(gap))
            );
            shorter_first += usize::from(a.gaps[0] < a.gaps[1]);
            lengths[a.length] = true;
            for pair in a.degrees[..a.length].windows(2) {
                assert!(pair[1] < LANE_COUNT);
                steps[(pair[1] + LANE_COUNT - pair[0]) % LANE_COUNT] = true;
            }
        }
        assert!((40..88).contains(&shorter_first));
        assert!(lengths[3..].iter().all(|seen| *seen));
        assert!(!steps[0] && steps[1..].iter().all(|seen| *seen));
    }

    #[test]
    fn bindings_replay_and_prefer_non_sliding_sounds() {
        let a = Ensemble::new(42, 48000.).bindings;
        assert_eq!(a, Ensemble::new(42, 48000.).bindings);
        assert_ne!(a, Ensemble::new(43, 48000.).bindings);
        let mut slides = 0;
        for seed in 0..100 {
            let bindings = Ensemble::new(seed, 48000.).bindings;
            for gesture in [Gesture::Strike, Gesture::Flutter, Gesture::Arpeggio] {
                assert!(bindings[..5].iter().any(|b| b.gesture == gesture));
            }
            let count = bindings
                .iter()
                .filter(|b| b.gesture == Gesture::Slide)
                .count();
            assert!(count <= 1);
            slides += count;
        }
        assert!((10..40).contains(&slides));
        for b in a {
            let mut degrees = [false; LANE_COUNT];
            for i in 0..LANE_COUNT {
                degrees[(b.root + i * b.stride) % LANE_COUNT] = true;
            }
            assert!(degrees.into_iter().all(|seen| seen));
        }
    }

    #[test]
    fn ringing_note_and_slide_follow_a_moving_lane() {
        let mut p = AudioProcessor::new(48000.);
        let f = p.harmony.resolve(PitchClass::F).unwrap();
        let a = p.harmony.resolve(PitchClass::A).unwrap();
        let start = p.harmony.frequency(f);
        let strike = Note {
            from: f,
            to: f,
            age: 50,
            length: 200,
            slide: 100,
            flutter: false,
            gain: 1.,
            pan: 0.5,
        };
        let slide = Note { to: a, ..strike };
        p.next_fifth(1.).unwrap();
        for _ in 0..24000 {
            p.harmony.advance();
        }
        let current = p.harmony.frequency(f);
        assert!(current > start && current < p.harmony.target_frequency(f));
        assert_eq!(strike.frequency(&p.harmony), current as f32);
        assert_eq!(
            slide.frequency(&p.harmony),
            (current * p.harmony.frequency(a)).sqrt() as f32
        );
    }

    #[test]
    fn mute_drops_patterns_and_notes_before_resuming() {
        let mut p = AudioProcessor::new(48000.);
        let group = p
            .ensemble
            .bindings
            .iter()
            .position(|b| b.gesture == Gesture::Arpeggio)
            .unwrap();
        p.play_element(group, 1);
        assert!(!p.ensemble.active);
        p.set_gain(0.8);
        p.play_element(group, 1);
        assert!(p.ensemble.sequences[group].is_some());
        for _ in 0..4096 {
            p.ensemble.sample(&p.harmony);
        }
        p.set_gain(0.);
        p.set_gain(0.8);
        assert!(p.ensemble.sequences.iter().all(Option::is_none));
        assert!(
            p.ensemble
                .instruments
                .iter()
                .flat_map(|i| &i.slots)
                .all(|s| s.note.is_none())
        );
        assert_eq!(p.ensemble.sample(&p.harmony), [0.; 2]);
    }
}
