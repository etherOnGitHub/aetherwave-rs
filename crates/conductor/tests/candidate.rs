use NavigationPreference::{Fifths, Modes};
use aetherwave_conductor::{HarmonicCandidate, NavigationPreference, candidates_with_preference};
use aetherwave_harmony::{
    context::HarmonicContext, mode::Mode, pitch::PitchClass, runtime::HarmonicRuntime,
};
use std::collections::BTreeSet;

fn contexts() -> impl Iterator<Item = HarmonicContext> {
    PitchClass::ALL.into_iter().flat_map(|root| {
        Mode::ALL
            .into_iter()
            .map(move |mode| HarmonicContext::new(root, mode))
    })
}

#[test]
fn every_pair_matches_independent_minimum_distance() {
    // Enumerate both possible pairings directly, without using the engine's solver.
    let distance = |a: u8, b: u8| a.abs_diff(b).min(12 - a.abs_diff(b));
    let mut checked = 0;
    for source in contexts() {
        for target in contexts() {
            let mut leaving = Vec::new();
            let mut arriving = Vec::new();
            for note in PitchClass::ALL {
                match (source.scale().contains(note), target.scale().contains(note)) {
                    (true, false) => leaving.push(note as u8),
                    (false, true) => arriving.push(note as u8),
                    _ => {}
                }
            }
            let cost = match (&leaving[..], &arriving[..]) {
                ([a], [x]) => Some(distance(*a, *x)),
                ([a, b], [x, y]) => Some(
                    (distance(*a, *x) + distance(*b, *y)).min(distance(*a, *y) + distance(*b, *x)),
                ),
                _ => None,
            };
            let moving = leaving.len() as u8;
            let expected = cost.map(|movement_cost| HarmonicCandidate {
                context: target,
                shared_pitches: 7 - moving,
                moving_pitches: moving,
                movement_cost,
            });
            assert_eq!(HarmonicCandidate::evaluate(source, target), expected);
            checked += 1;
        }
    }
    assert_eq!(checked, 84 * 84);
}

#[test]
fn navigation_is_repeatable_distinct_and_playable() {
    for source in contexts() {
        for preference in [Fifths, Modes] {
            let first: Vec<_> = candidates_with_preference(source, preference).collect();
            assert!(
                first
                    .iter()
                    .copied()
                    .eq(candidates_with_preference(source, preference))
            );
            assert!(!first.is_empty());
            let mut pitches = BTreeSet::new();
            for candidate in first {
                assert!(pitches.insert(candidate.context.scale().bits()));
                assert_ne!(source.scale(), candidate.context.scale());
                assert_eq!(
                    Some(candidate),
                    HarmonicCandidate::evaluate(source, candidate.context)
                );
                let mut runtime = HarmonicRuntime::new(source).unwrap();
                runtime.transition_to(candidate.context, 8).unwrap();
                assert_eq!(
                    runtime.active_mask().count_ones(),
                    u32::from(candidate.moving_pitches)
                );
                for _ in 0..8 {
                    runtime.advance();
                }
                assert_eq!(runtime.settled_context(), candidate.context);
                assert!(!runtime.is_transitioning());
            }
        }
    }
}

#[test]
fn priority_changes_interpretation_without_adding_pitch_collections() {
    for source in contexts() {
        let masks = |policy| {
            candidates_with_preference(source, policy)
                .map(|c| c.context.scale().bits())
                .collect::<BTreeSet<_>>()
        };
        assert_eq!(masks(Fifths), masks(Modes));
    }
    let c = HarmonicContext::new(PitchClass::C, Mode::Ionian);
    let equivalent = |policy| {
        candidates_with_preference(c, policy)
            .find(|x| x.context.scale() == c.fifth().scale())
            .unwrap()
            .context
    };
    assert_eq!(equivalent(Fifths), c.fifth());
    assert_eq!(equivalent(Modes), c.with_mode(Mode::Lydian));
}

#[test]
fn reachability_from_every_starting_context() {
    // The conductor can switch policy at each decision.
    for start in contexts() {
        let mut reachable = vec![start];
        let mut i = 0;
        while i < reachable.len() {
            let source = reachable[i];
            for next in [Fifths, Modes]
                .into_iter()
                .flat_map(|p| candidates_with_preference(source, p))
            {
                if !reachable.contains(&next.context) {
                    reachable.push(next.context);
                }
            }
            i += 1;
        }
        let scales: BTreeSet<_> = reachable.iter().map(|c| c.scale().bits()).collect();
        assert_eq!(scales.len(), 12);
        assert_eq!(reachable.len(), 84, "unreachable contexts from {start:?}");
    }
}
