use crate::{candidate::NavigationPreference, selection::ScoredCandidate};

#[derive(Debug, Clone, Copy)]
pub struct MusicalDecision {
    pub selection: ScoredCandidate,
    pub navigation: NavigationPreference,
    pub glide_seconds: f64,
    pub rest_seconds: f64,
}

impl MusicalDecision {
    #[inline]
    pub fn duration_seconds(&self) -> f64 {
        self.glide_seconds + self.rest_seconds
    }
}
