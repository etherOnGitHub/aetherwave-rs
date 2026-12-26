use aetherwave_harmony::context::HarmonicContext;

use crate::{
    candidate::NavigationPreference,
    clock::{ClockError, MusicalClock},
    decision::MusicalDecision,
    memory::MusicalMemory,
    random::RandomStreams,
    scoring::MusicalPreferences,
    selection::SelectionPool,
};

const INITIAL_REST_MIN: f64 = 10.0;
const INITIAL_REST_MAX: f64 = 20.0;
const GLIDE_MIN: f64 = 6.0;
const GLIDE_MAX: f64 = 20.0;
const REST_MIN: f64 = 8.0;
const REST_MAX: f64 = 30.0;
const MODE_NAVIGATION_CHANCE: f64 = 0.35;
const RETRY_SECONDS: f64 = 5.0;

#[derive(Debug, Clone)]
pub struct Conductor {
    seed: u64,
    streams: RandomStreams,
    clock: MusicalClock,
    memory: MusicalMemory,
    preferences: MusicalPreferences,
    pending: Option<MusicalDecision>,
    last_decision: Option<MusicalDecision>,
    decision_count: u64,
}

impl Conductor {
    pub fn new(
        sample_rate: f32,
        sample_position: u64,
        seed: u64,
        initial_context: HarmonicContext,
    ) -> Result<Self, ClockError> {
        let mut streams = RandomStreams::new(seed);
        let mut clock = MusicalClock::new(sample_rate)?;
        let mut memory = MusicalMemory::new();

        memory.record(initial_context);

        let initial_rest = streams
            .timing
            .range_f64(INITIAL_REST_MIN, INITIAL_REST_MAX)
            .ok_or(ClockError::InvalidDuration)?;

        clock.schedule(sample_position, initial_rest)?;

        Ok(Self {
            seed,
            streams,
            clock,
            memory,
            preferences: MusicalPreferences::default(),
            pending: None,
            last_decision: None,
            decision_count: 0,
        })
    }

    fn generate_decision(&mut self, current: HarmonicContext) -> Option<MusicalDecision> {
        let navigation = if self.streams.harmony.chance(MODE_NAVIGATION_CHANCE) {
            NavigationPreference::Modes
        } else {
            NavigationPreference::Fifths
        };

        let pool = SelectionPool::generate(current, navigation, &self.memory, &self.preferences);

        let selection = pool.select(&mut self.streams.harmony)?;

        let glide_seconds = self.streams.timing.range_f64(GLIDE_MIN, GLIDE_MAX)?;

        let rest_seconds = self.streams.timing.range_f64(REST_MIN, REST_MAX)?;

        Some(MusicalDecision {
            selection,
            navigation,
            glide_seconds,
            rest_seconds,
        })
    }

    pub fn poll(
        &mut self,
        sample_position: u64,
        current: HarmonicContext,
    ) -> Result<Option<MusicalDecision>, ClockError> {
        if self.pending.is_some() {
            return Ok(None);
        }

        if !self.clock.take_due(sample_position) {
            return Ok(None);
        }

        let Some(decision) = self.generate_decision(current) else {
            self.clock.schedule(sample_position, RETRY_SECONDS)?;
            return Ok(None);
        };

        self.pending = Some(decision);

        Ok(Some(decision))
    }

    pub fn accept(&mut self, sample_position: u64) -> Result<bool, ClockError> {
        let Some(decision) = self.pending else {
            return Ok(false);
        };

        self.clock
            .schedule(sample_position, decision.duration_seconds())?;

        self.memory.record(decision.selection.candidate.context);

        self.last_decision = Some(decision);

        self.pending = None;

        self.decision_count = self.decision_count.saturating_add(1);

        Ok(true)
    }

    pub fn reject(&mut self, sample_position: u64) -> Result<bool, ClockError> {
        if self.pending.is_none() {
            return Ok(false);
        }

        self.clock.schedule(sample_position, RETRY_SECONDS)?;

        self.pending = None;

        Ok(true)
    }

    pub const fn seed(&self) -> u64 {
        self.seed
    }

    pub const fn decision_count(&self) -> u64 {
        self.decision_count
    }

    pub const fn pending(&self) -> Option<MusicalDecision> {
        self.pending
    }

    pub const fn last_decision(&self) -> Option<MusicalDecision> {
        self.last_decision
    }

    pub const fn memory(&self) -> &MusicalMemory {
        &self.memory
    }

    pub const fn clock(&self) -> &MusicalClock {
        &self.clock
    }

    pub const fn preferences(&self) -> &MusicalPreferences {
        &self.preferences
    }
}
