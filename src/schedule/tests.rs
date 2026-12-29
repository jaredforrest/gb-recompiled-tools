use super::*;
use trace::Slice;

fn sample(work: u64) -> Slice {
    Slice {
        ticks: 70_224,
        done: 1,
        work,
        b: work,
        ..Default::default()
    }
}

#[test]
fn debt_expires_only_after_recovery() {
    let r = replay(
        &[sample(5000), sample(26000), sample(18000), sample(2000)],
        0,
        false,
    );
    assert_eq!(r.minimum, 44000 * US - 2 * FRAME);
    assert_eq!(r.critical, 3);
    assert_eq!(late(&r.events, r.minimum), 0);
    assert_eq!(late(&r.events, r.minimum - 1), 1);
    assert_eq!(r.events[1].poll, FRAME);
    assert_eq!(r.events[2].poll, r.events[1].finish);
    assert_eq!(late(&r.events, 0), 2);
}

#[test]
fn captured_gaps_are_not_added_twice() {
    let mut seq = [sample(5000); 2];
    seq[1].b = 18500;
    let observed = replay(&seq, 0, true);
    assert_eq!(observed.images[1].finish, 23500 * US);
    assert_eq!(
        replay(&seq, 100 * US, false).images[1].finish,
        FRAME + 5100 * US
    );
}

#[test]
fn no_frame_during_transition_still_charges_work() {
    let mut seq = [sample(24000), sample(4000)];
    seq[0].done = 0;
    let r = replay(&seq, 0, false);
    assert_eq!(r.images.len(), 1);
    assert_eq!(r.minimum, 24000 * US - FRAME);
    assert_eq!(display(&r.images, FRAME, 0, 0).missed, 0);
}

#[test]
fn newest_due_is_inclusive_and_misses_can_show_older_images() {
    let r = replay(
        &[sample(5000), sample(20000), sample(5000), sample(6000)],
        0,
        false,
    );
    let a = display(&r.images, 2 * FRAME, 0, 0);
    assert_eq!((a.eligible, a.missed, a.repeats), (2, 1, 0));
    assert_eq!(a.required, 20000 * US - FRAME);
    assert_eq!(display(&r.images, 2 * FRAME, 0, a.required).missed, 0);
    assert_eq!(display(&r.images, 2 * FRAME, 0, a.required - 1).missed, 1);
}

#[test]
fn input_wait_is_weighted_by_time_between_selected_polls() {
    let r = replay(&[sample(5000); 6], 0, false);
    let d = display(&r.images, 2 * FRAME, 0, US);
    assert_eq!(d.age, 3 * (FRAME + US));
    assert_eq!(d.weighted / (2 * d.weight), 2 * FRAME + US);
    assert_eq!(d.worst, 3 * FRAME + US);
}

#[test]
fn audio_blocks_are_never_credited_before_completion() {
    let r = replay(&[sample(21000); 3], 0, false);
    let a = r.audio;
    assert_eq!(a.arrivals.len(), 3);
    assert_eq!(a.minimum, 63000 * US - 2 * audio::BLOCK);
    assert_eq!(a.stats(a.minimum).0, 0);
    assert_eq!(a.stats(a.minimum - 1).0, 1);
}

#[test]
fn measured_capture_matches_backlog_and_clock_bound() -> Result<()> {
    let stream = trace::board(include_str!("../../benchmarks/geometry/fleck.trace"))?;
    let r = replay(&stream, 0, false);
    assert_eq!((r.images.len(), r.events.len()), (26366, 26426));
    assert_eq!((r.minimum.div_ceil(US), r.critical), (15792, 6));
    for phase in [0, FRAME / 2, FRAME, PANEL - 1] {
        assert_eq!(display(&r.images, PANEL, phase, FRAME).missed, 0);
    }
    Ok(())
}

#[test]
fn bounded_display_delay_handles_every_recent_capture() -> Result<()> {
    for text in [
        include_str!("../../benchmarks/geometry/fleck.trace"),
        include_str!("../../benchmarks/geometry/wordpc.trace"),
        include_str!("../../benchmarks/geometry/relay.trace"),
    ] {
        let stream = trace::board(text)?;
        let r = replay(&stream, 250 * US, false);
        assert_eq!(late(&r.events, 18_000 * US), 0);
        assert_eq!(r.audio.stats(45_000 * US), (0, 3));
        assert_eq!(
            late(&replay(&stream, 500 * US, false).events, 18_000 * US),
            1
        );
        for phase in [0, FRAME / 2, FRAME, PANEL - 1] {
            let d = display(&r.images, PANEL, phase, 18_000 * US);
            assert_eq!(d.missed, 0);
            assert!(d.queued <= 4);
        }
    }
    Ok(())
}

#[test]
fn mailbox_can_present_a_completed_image_before_guest_end() {
    let r = replay(&[sample(5000); 5], 0, false);
    assert_eq!(mailbox(&r.images, 2 * FRAME, 5000 * US), 5000 * US + FRAME);
}
