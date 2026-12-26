pub mod candidate;
pub mod clock;
pub mod conductor;
pub mod decision;
pub mod memory;
pub mod random;
pub mod scoring;
pub mod selection;

pub use candidate::{HarmonicCandidate, NavigationPreference, candidates_with_preference};
pub use clock::{ClockError, MusicalClock};
pub use conductor::Conductor;
pub use decision::MusicalDecision;
pub use memory::{MEMORY_CAPACITY, MusicalMemory};
pub use random::{RandomStreams, SplitMix64};
pub use scoring::{CandidateScore, MusicalPreferences, score_candidate};
pub use selection::{ScoredCandidate, SelectionPool};
