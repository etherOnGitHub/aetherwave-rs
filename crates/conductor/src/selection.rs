use aetherwave_harmony::context::HarmonicContext;

use crate::{
    candidate::{
        HarmonicCandidate, MAX_CANDIDATES, NavigationPreference, candidates_with_preference,
    },
    memory::MusicalMemory,
    random::SplitMix64,
    scoring::{CandidateScore, MusicalPreferences, score_candidate},
};

#[derive(Debug, Clone, Copy)]
pub struct ScoredCandidate {
    pub candidate: HarmonicCandidate,
    pub score: CandidateScore,
    pub cumulative_weight: f64,
}

#[derive(Debug, Clone)]
pub struct SelectionPool {
    entries: [Option<ScoredCandidate>; MAX_CANDIDATES],
    len: usize,
    total_weight: f64,
}

impl SelectionPool {
    pub const fn new() -> Self {
        Self {
            entries: [None; MAX_CANDIDATES],
            len: 0,
            total_weight: 0.0,
        }
    }

    fn push(&mut self, candidate: HarmonicCandidate, score: CandidateScore) -> bool {
        if self.len >= MAX_CANDIDATES {
            return false;
        }

        let weight = score.total();

        if !weight.is_finite() || weight <= 0.0 {
            return false;
        }

        let cumulative_weight = self.total_weight + weight;

        if !cumulative_weight.is_finite() || cumulative_weight <= self.total_weight {
            return false;
        }

        self.entries[self.len] = Some(ScoredCandidate {
            candidate,
            score,
            cumulative_weight,
        });

        self.total_weight = cumulative_weight;
        self.len += 1;

        true
    }

    pub fn iter(&self) -> impl Iterator<Item = &ScoredCandidate> + '_ {
        self.entries[..self.len].iter().flatten()
    }

    pub fn generate(
        current: HarmonicContext,
        preference: NavigationPreference,
        memory: &MusicalMemory,
        preferences: &MusicalPreferences,
    ) -> Self {
        let mut pool = Self::new();

        for candidate in candidates_with_preference(current, preference) {
            let score = score_candidate(&candidate, memory, preferences);

            pool.push(candidate, score);
        }
        pool
    }

    pub fn select(&self, random: &mut SplitMix64) -> Option<ScoredCandidate> {
        if self.is_empty() {
            return None;
        }

        let threshold = random.next_f64() * self.total_weight;

        for entry in self.iter() {
            if threshold < entry.cumulative_weight {
                return Some(*entry);
            }
        }
        self.entries[self.len - 1]
    }

    pub fn probability(&self, index: usize) -> Option<f64> {
        let entry = self.entries.get(index)?.as_ref()?;
        Some(entry.score.total() / self.total_weight)
    }

    #[inline]
    pub const fn total_weight(&self) -> f64 {
        self.total_weight
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Default for SelectionPool {
    fn default() -> Self {
        Self::new()
    }
}
