use aetherwave_conductor::{ClockError, MusicalClock, RandomStreams};

#[test]
fn rejects_invalid_sample_rates() {
    for rate in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(matches!(
            MusicalClock::new(rate),
            Err(ClockError::InvalidSampleRate)
        ));
    }
}

#[test]
fn idle_and_cancelled_clocks_have_no_deadline() {
    let mut clock = MusicalClock::new(48_000.0).unwrap();
    for _ in 0..2 {
        assert!(!clock.is_scheduled());
        assert!(!clock.take_due(100_000));
        assert_eq!(clock.remaining_samples(100_000), None);
        assert_eq!(clock.remaining_seconds(100_000), None);
        assert_eq!(clock.progress(100_000), None);
        clock.schedule(100_000, 1.0).unwrap();
        clock.cancel();
    }
}

#[test]
fn exact_deadline_fires_once_at_each_sample_rate() {
    for rate in [44_100, 48_000, 96_000] {
        let mut clock = MusicalClock::new(rate as f32).unwrap();
        let start = 100;
        let end = start + rate * 2;
        clock.schedule(start, 2.0).unwrap();
        assert_eq!(clock.progress(start), Some(0.0));
        assert_eq!(clock.remaining_seconds(start + rate), Some(1.0));
        assert_eq!(clock.progress(start + rate), Some(0.5));
        assert!(!clock.take_due(end - 1));
        assert_eq!(clock.remaining_samples(end - 1), Some(1));
        assert!(clock.is_due(end));
        assert!(clock.take_due(end));
        assert!(!clock.take_due(end));
        assert!(!clock.take_due(end + 1));
    }
}

#[test]
fn a_late_poll_does_not_miss_the_event() {
    let mut clock = MusicalClock::new(48_000.0).unwrap();
    clock.schedule(0, 0.01).unwrap();
    // The 480-sample deadline falls between two 128-frame block boundaries.
    assert!(!clock.is_due(384));
    assert_eq!(clock.progress(512), Some(1.0));
    assert_eq!(clock.remaining_samples(512), Some(0));
    assert!(clock.take_due(512));
    assert!(!clock.is_scheduled());
}

#[test]
fn rounding_preserves_a_minimum_one_sample_delay() {
    let mut clock = MusicalClock::new(8.0).unwrap();
    for (seconds, samples) in [(1e-9, 1), (0.18, 1), (0.1875, 2), (0.24, 2)] {
        clock.schedule(0, seconds).unwrap();
        assert_eq!(clock.remaining_samples(0), Some(samples));
        assert!(!clock.is_due(0));
    }
}

#[test]
fn rescheduling_replaces_the_old_deadline() {
    let mut clock = MusicalClock::new(48_000.0).unwrap();
    clock.schedule(0, 1.0).unwrap();
    clock.schedule(24_000, 1.0).unwrap();
    assert!(!clock.is_due(48_000));
    assert!(clock.take_due(72_000));
}

#[test]
fn rejected_replacements_leave_the_existing_event_intact() {
    let mut clock = MusicalClock::new(48_000.0).unwrap();
    clock.schedule(0, 1.0).unwrap();
    for seconds in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            clock.schedule(42, seconds),
            Err(ClockError::InvalidDuration)
        );
    }
    for seconds in [1e16, f64::MAX] {
        assert_eq!(
            clock.schedule(42, seconds),
            Err(ClockError::DurationOverflow)
        );
    }
    assert_eq!(clock.remaining_samples(42), Some(47_958));
    assert!(clock.take_due(48_000));
}

#[test]
fn deadline_survives_sample_counter_wraparound() {
    let mut clock = MusicalClock::new(8.0).unwrap();
    clock.schedule(u64::MAX - 3, 1.0).unwrap();
    assert_eq!(clock.progress(0), Some(0.5));
    assert_eq!(clock.remaining_samples(3), Some(1));
    assert!(!clock.take_due(3));
    assert!(clock.take_due(4));
}

#[test]
fn timing_replays_despite_extra_timbre_draws() {
    let replay = |extra_draws: usize| {
        let mut streams = RandomStreams::new(42);
        let mut clock = MusicalClock::new(48_000.0).unwrap();
        let mut now = 0;
        std::array::from_fn::<_, 128, _>(|_| {
            for _ in 0..extra_draws {
                streams.timbre.next_f32();
            }
            let seconds = streams.timing.range_f64(15.0, 45.0).unwrap();
            clock.schedule(now, seconds).unwrap();
            let duration = clock.remaining_samples(now).unwrap();
            assert!((720_000..=2_160_000).contains(&duration));
            now += duration;
            assert!(clock.take_due(now));
            now
        })
    };
    assert_eq!(replay(0), replay(17));
}
