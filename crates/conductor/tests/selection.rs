use aetherwave_conductor::{
    MusicalMemory, MusicalPreferences,
    NavigationPreference::{Fifths, Modes},
    RandomStreams, SelectionPool, SplitMix64,
};
use aetherwave_harmony::{context::HarmonicContext, mode::Mode, pitch::PitchClass};

const HOME: HarmonicContext = HarmonicContext::new(PitchClass::C, Mode::Ionian);

fn pool(memory: &MusicalMemory, preferences: &MusicalPreferences) -> SelectionPool {
    SelectionPool::generate(HOME, Fifths, memory, preferences)
}

#[test]
fn empty_selection_preserves_random_state() {
    let empty = SelectionPool::new();
    let mut rng = SplitMix64::new(42);
    let mut control = rng.clone();
    assert!(empty.select(&mut rng).is_none());
    assert_eq!(empty.probability(0), None);
    assert_eq!(rng.next_u64(), control.next_u64());
}

#[test]
fn rejects_unusable_weights_without_losing_valid_destinations() {
    // C Ionian in fifths mode offers two Ionian choices and C Dorian.
    for ionian in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let prefs = MusicalPreferences {
            ionian,
            ..Default::default()
        };
        let choices = pool(&MusicalMemory::new(), &prefs);
        assert_eq!(choices.len(), 1);
        assert_eq!(choices.probability(0), Some(1.0));
        let pick = choices.select(&mut SplitMix64::new(7)).unwrap();
        assert_eq!(pick.candidate.context, HOME.with_mode(Mode::Dorian));
        let disabled = MusicalPreferences {
            dorian: 0.0,
            ..prefs
        };
        assert!(pool(&MusicalMemory::new(), &disabled).is_empty());
    }
}

#[test]
fn every_default_pool_has_ordered_boundaries_and_unit_mass() {
    let mut rng = SplitMix64::new(1);
    for root in PitchClass::ALL {
        for mode in Mode::ALL {
            for policy in [Fifths, Modes] {
                let current = HarmonicContext::new(root, mode);
                let choices = SelectionPool::generate(
                    current,
                    policy,
                    &MusicalMemory::new(),
                    &MusicalPreferences::default(),
                );
                let mut boundary = 0.0;
                let mut sum = 0.0;
                for (i, entry) in choices.iter().enumerate() {
                    assert!(entry.cumulative_weight > boundary);
                    let probability = choices.probability(i).unwrap();
                    let width = entry.cumulative_weight - boundary;
                    assert!((probability - width / choices.total_weight()).abs() < 1e-12);
                    boundary = entry.cumulative_weight;
                    sum += probability;
                }
                assert!((sum - 1.0).abs() < 1e-12);
                assert_eq!(boundary, choices.total_weight());
                assert_eq!(choices.probability(choices.len()), None);
                assert_eq!(choices.probability(usize::MAX), None);
                assert!(choices.select(&mut rng).is_some());
            }
        }
    }
}

#[test]
fn successful_selection_replays_with_one_draw_per_pick() {
    let choices = pool(&MusicalMemory::new(), &MusicalPreferences::default());
    let mut rng = SplitMix64::new(42);
    let mut control = rng.clone();
    for _ in 0..1024 {
        let draw = control.next_f64();
        let expected = choices
            .iter()
            .find(|e| draw < e.cumulative_weight / choices.total_weight())
            .unwrap();
        assert_eq!(
            choices.select(&mut rng).unwrap().candidate,
            expected.candidate
        );
    }
    assert_eq!(rng.next_u64(), control.next_u64());
}

#[test]
fn recent_visits_reduce_normalised_selection_probability() {
    let mut memory = MusicalMemory::new();
    let prefs = MusicalPreferences::default();
    let before = pool(&memory, &prefs);
    let first = before.iter().next().unwrap().candidate.context;
    memory.record(first);
    memory.record(HOME);
    let after = pool(&memory, &prefs);
    assert_eq!(first, after.iter().next().unwrap().candidate.context);
    assert!(after.probability(0).unwrap() < before.probability(0).unwrap());
}

#[test]
fn fixed_pool_frequencies_track_calculated_probabilities() {
    let choices = pool(&MusicalMemory::new(), &MusicalPreferences::default());
    let mut rng = SplitMix64::new(2026);
    let mut counts = vec![0; choices.len()];
    for _ in 0..100_000 {
        let pick = choices.select(&mut rng).unwrap();
        let index = choices
            .iter()
            .position(|e| e.candidate == pick.candidate)
            .unwrap();
        counts[index] += 1;
    }
    for (i, count) in counts.into_iter().enumerate() {
        let expected = choices.probability(i).unwrap();
        let observed = f64::from(count) / 100_000.0;
        println!(
            "{:?}: expected {expected:.5}, observed {observed:.5}",
            choices.iter().nth(i).unwrap().candidate.context
        );
        assert!((observed - expected).abs() < 0.005);
    }
}

#[test]
#[ignore = "long-run comparison: cargo test -p aetherwave-conductor --test selection -- --ignored --nocapture"]
fn simulate_harmonic_navigation() {
    // Keep the same random draws in both runs. The control omits memory penalties only.
    for use_memory in [true, false] {
        let mut streams = RandomStreams::new(42);
        let prefs = MusicalPreferences::default();
        let mut history = MusicalMemory::new();
        let empty = MusicalMemory::new();
        let mut current = HOME;
        history.record(current);
        let mut visits = [[0_u32; 12]; 7];
        let mut reversals = 0;
        let mut pitch_reversals = 0;
        let mut repeats = 0;
        let mut scale_returns = 0;
        let mut movement = 0_u32;
        let mut shared = 0_u32;
        let mut one_lane = 0;
        for _ in 0..100_000 {
            let policy = if streams.harmony.chance(0.35) {
                Modes
            } else {
                Fifths
            };
            let memory = if use_memory { &history } else { &empty };
            let choices = SelectionPool::generate(current, policy, memory, &prefs);
            let next = choices.select(&mut streams.harmony).unwrap().candidate;
            assert_ne!(current.scale(), next.context.scale());
            pitch_reversals += usize::from(
                history
                    .recent(1)
                    .is_some_and(|prev| prev.scale() == next.context.scale()),
            );
            reversals += usize::from(history.recent(1) == Some(next.context));
            repeats += usize::from(history.context_age(next.context).is_some());
            scale_returns += usize::from(history.scale_age(next.context).is_some());
            movement += u32::from(next.movement_cost);
            shared += u32::from(next.shared_pitches);
            one_lane += usize::from(next.moving_pitches == 1);
            current = next.context;
            history.record(current);
            let mode = Mode::ALL.iter().position(|&m| m == current.mode).unwrap();
            visits[mode][current.root.index()] += 1;
        }
        let roots: [u32; 12] = std::array::from_fn(|i| visits.iter().map(|row| row[i]).sum());
        let modes = visits.map(|row| row.iter().sum::<u32>());
        let distinct = visits.iter().flatten().filter(|&&v| v != 0).count();
        println!(
            "memory={use_memory} distinct={distinct} pitch_reversals={pitch_reversals} reversals={reversals} repeats={repeats} scale_returns={scale_returns} one_lane={one_lane} movement={movement} shared={shared}"
        );
        println!("roots={roots:?} modes={modes:?}");
        assert_eq!(distinct, 84);
    }
}
