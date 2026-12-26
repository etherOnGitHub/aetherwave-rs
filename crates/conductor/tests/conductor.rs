use aetherwave_conductor::{ClockError, Conductor, MEMORY_CAPACITY, MusicalDecision};
use aetherwave_harmony::{
    context::HarmonicContext, mode::Mode, pitch::PitchClass, runtime::HarmonicRuntime,
};

const HOME: HarmonicContext = HarmonicContext::new(PitchClass::C, Mode::Ionian);
const RATE: f32 = 48_000.0;

// Jump to a deadline without rendering the intervening audio.
fn deadline(c: &Conductor, now: u64) -> u64 {
    now.wrapping_add(c.clock().remaining_samples(now).unwrap())
}

fn propose(c: &mut Conductor, now: u64, context: HarmonicContext) -> MusicalDecision {
    c.poll(now, context).unwrap().expect("expected a proposal")
}

#[test]
fn invalid_sample_rates_are_rejected() {
    for rate in [0.0, -1.0, f32::INFINITY, f32::NAN] {
        assert!(matches!(
            Conductor::new(rate, 0, 42, HOME),
            Err(ClockError::InvalidSampleRate)
        ));
    }
}

#[test]
fn first_deadline_is_relative_to_session_start_even_across_wrap() {
    for rate in [44_100.0, RATE, 96_000.0] {
        for start in [123, u64::MAX - 256] {
            let mut c = Conductor::new(rate, start, 42, HOME).unwrap();
            assert_eq!(c.seed(), 42);
            assert_eq!(c.memory().recent(0), Some(HOME));
            assert!((10.0..=20.0).contains(&c.clock().remaining_seconds(start).unwrap()));
            let due = deadline(&c, start);
            assert!(c.poll(due - 1, HOME).unwrap().is_none());
            let decision = propose(&mut c, due, HOME);
            assert!((6.0..=20.0).contains(&decision.glide_seconds));
            assert!((8.0..=30.0).contains(&decision.rest_seconds));
        }
    }
}

#[test]
fn pending_blocks_duplicate_proposals_until_accepted() {
    let mut c = Conductor::new(RATE, 0, 7, HOME).unwrap();
    assert!(!c.accept(0).unwrap());
    assert!(!c.reject(0).unwrap());
    let due = deadline(&c, 0);
    let decision = propose(&mut c, due, HOME);
    let accepted = due + 128;
    assert!(c.poll(accepted, HOME).unwrap().is_none());
    assert_eq!(c.decision_count(), 0);
    assert_eq!(c.memory().len(), 1);
    assert!(c.last_decision().is_none());
    assert_eq!(
        c.pending().unwrap().selection.candidate,
        decision.selection.candidate
    );
    assert!(c.accept(accepted).unwrap());
    assert!(!c.accept(accepted).unwrap());
    assert!(c.pending().is_none());
    assert_eq!(c.decision_count(), 1);
    assert_eq!(
        c.memory().recent(0),
        Some(decision.selection.candidate.context)
    );
    assert_eq!(c.memory().recent(1), Some(HOME));
    let samples =
        ((decision.glide_seconds + decision.rest_seconds) * f64::from(RATE)).round() as u64;
    assert_eq!(c.clock().remaining_samples(accepted), Some(samples));
}

#[test]
fn rejection_preserves_last_commit_and_retries_after_five_seconds() {
    let mut c = Conductor::new(RATE, 0, 99, HOME).unwrap();
    let first = deadline(&c, 0);
    let accepted = propose(&mut c, first, HOME).selection.candidate;
    assert!(c.accept(first).unwrap());
    let second = deadline(&c, first);
    propose(&mut c, second, accepted.context);
    assert!(c.reject(second).unwrap());
    assert!(!c.reject(second).unwrap());
    assert!(!c.accept(second).unwrap());
    assert_eq!(c.decision_count(), 1);
    assert_eq!(c.last_decision().unwrap().selection.candidate, accepted);
    assert!(c.memory().iter().eq([accepted.context, HOME]));
    assert!(
        c.poll(second + 239_999, accepted.context)
            .unwrap()
            .is_none()
    );
    propose(&mut c, second + 240_000, accepted.context);
}

#[test]
fn polling_frequency_and_sample_rate_do_not_change_seeded_choices() {
    let mut a = Conductor::new(44_100.0, 0, 42, HOME).unwrap();
    let mut b = Conductor::new(96_000.0, 0, 42, HOME).unwrap();
    let (mut x, mut y, mut context) = (0, 0, HOME);
    for _ in 0..512 {
        x = deadline(&a, x);
        y = deadline(&b, y);
        assert!(a.poll(x - 128, context).unwrap().is_none());
        let left = propose(&mut a, x, context);
        let right = propose(&mut b, y, context);
        assert_eq!(left.navigation, right.navigation);
        assert_eq!(left.selection.candidate, right.selection.candidate);
        assert_eq!(left.glide_seconds, right.glide_seconds);
        assert_eq!(left.rest_seconds, right.rest_seconds);
        context = left.selection.candidate.context;
        assert!(a.accept(x).unwrap() && b.accept(y).unwrap());
    }
    assert_eq!(a.memory().len(), MEMORY_CAPACITY);
}

#[test]
fn runtime_finishes_each_glide_before_next_decision() {
    // A low virtual clock rate exercises every trajectory step without a synthesiser.
    let rate = 100.0;
    let mut c = Conductor::new(rate, 0, 42, HOME).unwrap();
    let mut runtime = HarmonicRuntime::new(HOME).unwrap();
    let mut now = 0;
    for count in 1..=256 {
        now = deadline(&c, now);
        let d = propose(&mut c, now, runtime.context());
        let samples = (d.glide_seconds * f64::from(rate)).round() as u32;
        let destination = d.selection.candidate.context;
        runtime.transition_to(destination, samples).unwrap();
        assert!(c.accept(now).unwrap());
        for _ in 0..samples {
            runtime.advance();
        }
        now += u64::from(samples);
        assert!(!runtime.is_transitioning());
        assert_eq!(runtime.settled_context(), destination);
        assert_eq!(c.memory().recent(0), Some(destination));
        assert_eq!(c.decision_count(), count);
        let rest = c.clock().remaining_seconds(now).unwrap();
        assert!((rest - d.rest_seconds).abs() <= 0.010001);
    }
}
