use aetherwave_conductor::{
    HarmonicCandidate, MusicalMemory, MusicalPreferences, NavigationPreference,
    candidates_with_preference, score_candidate,
};
use aetherwave_harmony::{context::HarmonicContext, mode::Mode, pitch::PitchClass};

const HOME: HarmonicContext = HarmonicContext::new(PitchClass::C, Mode::Ionian);

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-12, "{actual} != {expected}");
}

#[test]
fn every_default_candidate_has_positive_finite_weight() {
    let prefs = MusicalPreferences::default();
    for root in PitchClass::ALL {
        for mode in Mode::ALL {
            let source = HarmonicContext::new(root, mode);
            for policy in [NavigationPreference::Fifths, NavigationPreference::Modes] {
                for candidate in candidates_with_preference(source, policy) {
                    let mut memory = MusicalMemory::new();
                    for _ in 0..=8 {
                        let score = score_candidate(&candidate, &memory, &prefs);
                        assert!(score.total().is_finite() && score.total() > 0.0);
                        memory.record(candidate.context);
                    }
                }
            }
        }
    }
}

#[test]
fn default_fifth_score_matches_the_closed_form() {
    let g = HarmonicCandidate::evaluate(HOME, HOME.fifth()).unwrap();
    let score = score_candidate(&g, &MusicalMemory::new(), &MusicalPreferences::default());
    let ratio = 6.0_f64 / 7.0;
    close(score.continuity, ratio * ratio.sqrt());
    close(score.movement, 1.0 / 1.35);
    close(score.total(), 0.12 * ratio * ratio.sqrt() / 1.35);
}

#[test]
fn exact_visits_decay_then_expire_at_capacity() {
    let prefs = MusicalPreferences::default();
    let g = HarmonicCandidate::evaluate(HOME, HOME.fifth()).unwrap();
    let mut memory = MusicalMemory::new();
    memory.record(g.context);
    for weight in [0.05_f64, 0.10, 0.25, 0.45, 0.65, 0.80, 0.90, 0.95, 1.0] {
        let score = score_candidate(&g, &memory, &prefs);
        close(score.context_recency, weight);
        close(score.scale_recency, weight.sqrt());
        memory.record(HOME);
    }
}

#[test]
fn relative_modes_only_incur_scale_penalty() {
    let mut memory = MusicalMemory::new();
    memory.record(HOME.with_mode(Mode::Lydian));
    let g = HarmonicCandidate::evaluate(HOME, HOME.fifth()).unwrap();
    let score = score_candidate(&g, &memory, &MusicalPreferences::default());
    close(score.context_recency, 1.0);
    close(score.scale_recency, 0.05_f64.sqrt());
}

#[test]
fn neutral_biases_leave_only_modal_taste() {
    let prefs = MusicalPreferences {
        continuity_bias: 0.0,
        movement_bias: 0.0,
        ..Default::default()
    };
    for (mode, weight) in Mode::ALL
        .into_iter()
        .zip([0.12, 0.25, 0.06, 0.22, 0.15, 0.18, 0.02])
    {
        let source = HOME.with_mode(mode);
        let candidate = HarmonicCandidate::evaluate(source, source.fifth()).unwrap();
        close(
            score_candidate(&candidate, &MusicalMemory::new(), &prefs).total(),
            weight,
        );
    }
}
