use aetherwave_conductor::{MEMORY_CAPACITY, MusicalMemory};
use aetherwave_harmony::{context::HarmonicContext, mode::Mode, pitch::PitchClass};

const HOME: HarmonicContext = HarmonicContext::new(PitchClass::C, Mode::Ionian);

#[test]
fn empty_history_has_no_matches() {
    let memory = MusicalMemory::default();
    assert!(memory.is_empty());
    assert!(!memory.is_full());
    assert_eq!(memory.iter().next(), None);
    assert_eq!(memory.context_age(HOME), None);
    assert_eq!(memory.root_age(HOME.root), None);
    assert_eq!(memory.scale_age(HOME), None);
    assert_eq!(memory.mode_count(HOME.mode), 0);
}

#[test]
fn partial_history_is_newest_first_and_rejects_invalid_ages() {
    let mut memory = MusicalMemory::new();
    memory.record(HOME);
    memory.record(HOME.fifth());
    assert_eq!(memory.len(), 2);
    assert!(memory.iter().eq([HOME.fifth(), HOME]));
    assert_eq!(memory.recent(2), None);
    assert_eq!(memory.recent(usize::MAX), None);
}

#[test]
fn duplicates_use_the_newest_match_but_count_every_visit() {
    let mut memory = MusicalMemory::new();
    for context in [HOME, HOME.fifth(), HOME, HOME.with_mode(Mode::Dorian)] {
        memory.record(context);
    }
    assert_eq!(memory.context_age(HOME), Some(1));
    assert_eq!(memory.root_age(HOME.root), Some(0));
    assert_eq!(memory.scale_age(HOME), Some(1));
    assert_eq!(memory.mode_count(Mode::Ionian), 3);
    assert_eq!(memory.mode_count(Mode::Dorian), 1);
}

#[test]
fn relative_modes_share_pitches_without_sharing_a_root() {
    let mut memory = MusicalMemory::new();
    memory.record(HOME);
    let relative = HarmonicContext::new(PitchClass::D, Mode::Dorian);
    assert_eq!(memory.context_age(relative), None);
    assert_eq!(memory.root_age(relative.root), None);
    assert_eq!(memory.scale_age(relative), Some(0));
}

#[test]
fn overwrites_match_a_chronological_reference() {
    // Only the test uses a growing history. The conductor retains eight visits.
    let mut memory = MusicalMemory::new();
    let mut history = Vec::new();
    for i in 0..10_000 {
        let next = HarmonicContext::new(PitchClass::ALL[i % 12], Mode::ALL[i % 7]);
        memory.record(next);
        history.push(next);
        let recent = history.iter().rev().take(MEMORY_CAPACITY).copied();
        assert!(memory.iter().eq(recent));
        assert_eq!(memory.len(), history.len().min(MEMORY_CAPACITY));
        assert_eq!(memory.is_full(), history.len() >= MEMORY_CAPACITY);
        if i >= MEMORY_CAPACITY {
            let expired = history[i - MEMORY_CAPACITY];
            assert_eq!(memory.context_age(expired), None);
            assert_eq!(memory.root_age(expired.root), None);
        }
    }
}

#[test]
fn clearing_a_wrapped_buffer_resets_the_next_write() {
    let mut memory = MusicalMemory::new();
    for _ in 0..MEMORY_CAPACITY + 3 {
        memory.record(HOME);
    }
    memory.clear();
    assert!(memory.is_empty());
    assert_eq!(memory.context_age(HOME), None);
    memory.record(HOME.fifth());
    assert!(memory.iter().eq([HOME.fifth()]));
}
