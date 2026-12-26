use crate::{candidate::HarmonicCandidate, memory::MusicalMemory};

use aetherwave_harmony::mode::Mode;

const RECENCY_WEIGHTS: [f64; 8] = [0.05, 0.10, 0.25, 0.45, 0.65, 0.80, 0.90, 0.95];

#[inline]
fn recency_weight(age: Option<usize>) -> f64 {
    age.and_then(|index| RECENCY_WEIGHTS.get(index).copied())
        .unwrap_or(1.0)
}

#[derive(Debug, Clone, Copy)]
pub struct MusicalPreferences {
    pub ionian: f64,
    pub dorian: f64,
    pub phrygian: f64,
    pub lydian: f64,
    pub mixolydian: f64,
    pub aeolian: f64,
    pub locrian: f64,

    pub continuity_bias: f64,
    pub movement_bias: f64,
}

impl Default for MusicalPreferences {
    fn default() -> Self {
        Self {
            ionian: 0.12,
            dorian: 0.25,
            phrygian: 0.06,
            lydian: 0.22,
            mixolydian: 0.15,
            aeolian: 0.18,
            locrian: 0.02,

            continuity_bias: 1.5,
            movement_bias: 0.35,
        }
    }
}

impl MusicalPreferences {
    #[inline]
    pub const fn mode_weight(&self, mode: Mode) -> f64 {
        match mode {
            Mode::Ionian => self.ionian,
            Mode::Dorian => self.dorian,
            Mode::Phrygian => self.phrygian,
            Mode::Lydian => self.lydian,
            Mode::Mixolydian => self.mixolydian,
            Mode::Aeolian => self.aeolian,
            Mode::Locrian => self.locrian,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CandidateScore {
    pub mode: f64,
    pub continuity: f64,
    pub movement: f64,
    pub context_recency: f64,
    pub scale_recency: f64,
}

impl CandidateScore {
    #[inline]
    pub fn total(&self) -> f64 {
        self.mode * self.continuity * self.movement * self.context_recency * self.scale_recency
    }
}

pub fn score_candidate(
    candidate: &HarmonicCandidate,
    memory: &MusicalMemory,
    preferences: &MusicalPreferences,
) -> CandidateScore {
    let mode = preferences.mode_weight(candidate.context.mode);

    let shared_ratio = f64::from(candidate.shared_pitches) / 7.0;

    let continuity = shared_ratio.powf(preferences.continuity_bias);

    let movement = 1.0 / (1.0 + f64::from(candidate.movement_cost) * preferences.movement_bias);

    let context_recency = recency_weight(memory.context_age(candidate.context));

    let scale_recency = recency_weight(memory.scale_age(candidate.context)).sqrt();

    CandidateScore {
        mode,
        continuity,
        movement,
        context_recency,
        scale_recency,
    }
}
