use super::*;

#[test]
fn seeded_openings_replay_the_same_stereo_audio() {
    // Include seeds beyond JavaScript's exact integer range.
    for seed in [0, 42, 1_u64 << 63, u64::MAX] {
        let mut a = AudioProcessor::seeded(48_000.0, seed);
        let mut b = AudioProcessor::seeded(48_000.0, seed);
        for p in [&mut a, &mut b] {
            p.set_gain(0.1);
            p.start_conductor(seed).unwrap();
            assert!(p.process(512));
        }
        assert_eq!(a.harmony.context(), b.harmony.context());
        assert_eq!(a.left, b.left);
        assert_eq!(a.right, b.right);
    }
}

#[test]
fn seeded_openings_cover_all_roots_and_modes_with_audible_output() {
    // Count all draws but render only the first occurrence of each opening.
    let mut counts = [[0_usize; OPENING_MODES.len()]; 12];
    for seed in 0..60_000 {
        let context = opening_context(seed);
        let mode = OPENING_MODES
            .iter()
            .position(|&m| m == context.mode)
            .unwrap();
        let count = &mut counts[context.root.index()][mode];
        *count += 1;
        if *count == 1 {
            let mut p = AudioProcessor::seeded(48_000.0, seed);
            assert_eq!(p.harmony.context(), context);
            p.set_gain(0.1);
            assert!(p.process(512));
            for channel in [&p.left, &p.right] {
                assert!(channel[..512].iter().all(|x| x.is_finite()));
                assert!(channel[..512].iter().any(|x| x.abs() > 1e-6));
            }
        }
    }
    // Broad bounds catch missing or heavily biased choices.
    for count in counts.into_iter().flatten() {
        assert!((800..=1200).contains(&count), "{count} openings");
    }
}

fn active(seed: u64) -> AudioProcessor {
    let mut p = AudioProcessor::new(48_000.0);
    p.set_gain(0.1);
    p.start_conductor(seed).unwrap();
    p
}

// Jump the scheduling clock only. Full audio continuity is checked separately.
fn position_before_event(p: &mut AudioProcessor, lead: u64) {
    let remaining = p
        .conductor()
        .unwrap()
        .clock()
        .remaining_samples(p.sample_position)
        .unwrap();
    p.sample_position += remaining - lead;
}

#[test]
fn manual_and_waiting_processors_match_direct_rendering() {
    let mut manual = AudioProcessor::new(48_000.0);
    manual.set_gain(0.1);
    let mut waiting = active(42);
    let mut reference = AudioProcessor::new(48_000.0);
    reference.set_gain(0.1);
    for n in [1, 63, 128, 257, MAX_FRAMES] {
        reference.render_span(0, n);
        for p in [&mut manual, &mut waiting] {
            assert!(p.process(n));
            assert_eq!(p.left[..n], reference.left[..n]);
            assert_eq!(p.right[..n], reference.right[..n]);
        }
    }
}

#[test]
fn block_end_deadline_waits_for_the_next_rendered_sample() {
    let mut p = active(42);
    position_before_event(&mut p, 128);
    assert!(p.process(128));
    assert!(p.process(0));
    assert!(!p.process(MAX_FRAMES + 1));
    assert_eq!(p.conductor().unwrap().decision_count(), 0);
    assert!(p.process(1));
    let c = p.conductor().unwrap();
    assert_eq!(c.decision_count(), 1);
    assert!(c.pending().is_none());
    let d = c.last_decision().unwrap();
    let duration = (d.glide_seconds * 48_000.0).round() as u32;
    assert_eq!(p.harmony.remaining_samples(), duration - 1);
    assert_eq!(p.harmony.context(), d.selection.candidate.context);
}

#[test]
fn split_block_matches_single_samples_and_telemetry() {
    let mut block = active(42);
    let mut single = active(42);
    for p in [&mut block, &mut single] {
        position_before_event(p, 75);
    }
    assert!(block.process(128));
    for i in 0..128 {
        assert!(single.process(1));
        assert_eq!(block.left[i].to_bits(), single.left[0].to_bits());
        assert_eq!(block.right[i].to_bits(), single.right[0].to_bits());
    }
    block.capture_telemetry();
    assert_eq!(
        block.telemetry,
        TelemetryFrame::from(single.harmony.snapshot())
    );
    assert_ne!(block.telemetry.active_mask, 0);
    assert_eq!(block.telemetry.settled_root, PitchClass::C as u8);
    assert!(block.telemetry.progress > 0.0);
}

#[test]
fn manual_commands_override_autonomy_but_gain_does_not() {
    for command in 0..4 {
        let mut p = active(7);
        p.set_gain(0.0);
        assert_eq!(p.conductor().unwrap().seed(), 7);
        match command {
            0 => p.next_fifth(1.0),
            1 => p.previous_fifth(1.0),
            2 => p.set_mode(Mode::Dorian, 1.0),
            _ => p.transition_seconds(p.harmony.context().fifth(), 1.0),
        }
        .unwrap();
        assert!(p.conductor().is_none());
        assert!(p.harmony.is_transitioning());
    }
}

#[test]
fn stopping_preserves_glide_and_restart_anchors_to_current_position() {
    let mut p = active(42);
    position_before_event(&mut p, 0);
    assert!(p.process(1));
    let remaining = p.harmony.remaining_samples();
    p.stop_conductor();
    assert!(p.process(128));
    assert_eq!(p.harmony.remaining_samples(), remaining - 128);
    p.start_conductor(99).unwrap();
    let c = p.conductor().unwrap();
    assert_eq!(c.decision_count(), 0);
    assert_eq!(c.memory().recent(0), Some(p.harmony.context()));
    assert_eq!(c.clock().progress(p.sample_position), Some(0.0));
}

#[test]
#[ignore = "render two minutes of stereo audio in release mode"]
fn continuous_stereo_replay() {
    let mut a = active(42);
    let mut b = active(42);
    // 3000 * 2048 / 48000 = 128 seconds, without skipping any samples.
    for _ in 0..3000 {
        assert!(a.process(2048));
        for start in (0..2048).step_by(128) {
            assert!(b.process(128));
            for (x, y) in [(&a.left, &b.left), (&a.right, &b.right)] {
                for i in 0..128 {
                    assert!(x[start + i].is_finite());
                    assert_eq!(x[start + i].to_bits(), y[i].to_bits());
                }
            }
        }
    }
    let count = a.conductor().unwrap().decision_count();
    assert!(count >= 3);
    assert_eq!(count, b.conductor().unwrap().decision_count());
    println!("128 seconds, {count} accepted decisions");
}

#[test]
#[ignore = "native timing diagnostic, run alone with --release and --nocapture"]
fn decision_block_timings() {
    use std::{hint::black_box, time::Instant};
    let mut times = [Vec::new(), Vec::new()];
    for seed in 0..1050 {
        let mut p = active(seed);
        position_before_event(&mut p, 192);
        for series in &mut times {
            let start = Instant::now();
            assert!(black_box(&mut p).process(128));
            let ns = start.elapsed().as_nanos();
            if seed >= 50 {
                series.push(ns);
            }
        }
        assert_eq!(p.conductor().unwrap().decision_count(), 1);
    }
    for (name, mut values) in ["waiting", "decision"].into_iter().zip(times) {
        values.sort_unstable();
        println!("{name}: median {} ns, p99 {} ns", values[499], values[989]);
    }
}
