//! Single board task. The callbacks here are synchronous IDF and InkBoy bindings.
use super::{
    audio::samples,
    gbrt::{play_slice, s3_halt_cycles, s3_step_cycles},
    state::{GBContext, GBPPU},
};
use crate::replay::{Pacer, Row, Slice, Stats};

extern "C" {
    fn esp_timer_get_time() -> i64;
    fn board_cycles() -> u32;
    fn board_begin(mode: u32) -> u32;
    fn board_report(
        ctx: *mut GBContext,
        stats: *const Stats,
        row: u32,
        end: u32,
        mode: u32,
        ticks: u32,
    );
    fn board_live();
    fn board_poll() -> u8;
    fn board_script(mask: u8) -> u8;
    fn board_present(pixels: *const u8);
    fn vTaskDelay(ticks: u32);
}

#[inline]
fn now() -> i64 {
    // SAFETY: The ESP timer reads the platform clock without borrowing caller storage.
    unsafe { esp_timer_get_time() }
}

unsafe fn present(ctx: *mut GBContext) {
    let ppu = (*ctx).ppu.cast::<GBPPU>();
    board_present(core::ptr::addr_of!((*ppu).framebuffer).cast());
}

/// Caller owns the context, a static route, and an exclusive, aligned PSRAM
/// trace buffer for the duration of the replay. No callback retains the trace.
#[no_mangle]
unsafe extern "C" fn ink_replay(
    ctx: *mut GBContext,
    mode: u32,
    route: *const Row,
    count: usize,
    buffer: *mut Slice,
    capacity: usize,
    length: *mut u32,
) -> u32 {
    let route = core::slice::from_raw_parts(route, count);
    let trace =
        core::slice::from_raw_parts_mut(buffer.cast::<core::mem::MaybeUninit<Slice>>(), capacity);
    let mut cursor = 0;
    let mut previous = 0;
    let epoch = now();
    #[cfg(playout)]
    super::gbrt::app::start_clock(epoch);
    let mut pacer = Pacer::new(epoch);
    for (index, row) in route.iter().enumerate() {
        let initial = (*ctx).total_interpreter_cycles;
        let mut stats = Stats::default();
        samples = 0;
        let start_ticks = board_begin(mode);
        let start = now();
        let mut last = start;
        for i in 0..row.count {
            let (delta, frame, pack, complete, cost) = measure_slice(ctx, mode, row, i, cursor);
            assert!(delta < 1 << 31);
            let gap = if previous == 0 {
                cost
            } else {
                (complete as u32).wrapping_sub(previous)
            };
            trace[cursor].write(Slice {
                guest: delta | (u32::from(frame) << 31),
                cost,
                pack,
                gap,
            });
            cursor += 1;
            previous = complete as u32;
            stats.record(delta, cost, frame);
            stats.step += u64::from(s3_step_cycles);
            stats.halt += u64::from(s3_halt_cycles);
            pace_slice(&mut pacer, delta, &mut last, &mut stats);
        }
        stats.elapsed = now() - start - stats.paused;
        let ticks = board_cycles().wrapping_sub(start_ticks);
        stats.interpreted = (*ctx).total_interpreter_cycles.wrapping_sub(initial);
        board_report(ctx, &stats, index as u32 + 1, cursor as u32, mode, ticks);
        assert_eq!((*ctx).has_unimplemented_interpreter_opcode, 0);
    }
    *length = cursor as u32;
    #[cfg(floor_probe)]
    return 0;
    #[cfg(not(floor_probe))]
    play_live(ctx, &mut pacer)
}

#[inline]
unsafe fn play_live(ctx: *mut GBContext, pacer: &mut Pacer) -> u32 {
    board_live();
    let start = now();
    #[cfg(not(playout))]
    let mut deadline = start;
    #[cfg(playout)]
    let mut stats = Stats::default();
    #[cfg(playout)]
    let mut last = start;
    let mut seen = 0;
    while now() - start < 12000000 {
        #[cfg(playout)]
        let start_poll = now();
        let mask = board_poll();
        seen |= mask;
        let delta = play_slice(ctx, mask);
        #[cfg(playout)]
        super::gbrt::app::timestamp(delta, start_poll);
        if (*ctx).frame_done != 0 {
            present(ctx)
        }
        #[cfg(playout)]
        pace_slice(pacer, delta, &mut last, &mut stats);
        #[cfg(not(playout))]
        {
            deadline += i64::from(delta) * 1000000 >> 22;
            vTaskDelay(((deadline - now()) / 1000).max(1) as u32);
        }
    }
    u32::from(seen)
}

#[inline]
unsafe fn pace_slice(pacer: &mut Pacer, delta: u32, last: &mut i64, stats: &mut Stats) {
    let deadline = pacer.advance(delta);
    #[cfg(playout)]
    super::gbrt::app::prefill_until(deadline);
    let delay = deadline - now();
    if delay > 1000 {
        vTaskDelay((delay / 1000) as u32)
    }
    #[cfg(not(playout))]
    if delay < -25000 {
        pacer.rebase(now())
    }
    let stamp = now();
    if stamp - *last >= 250000 {
        vTaskDelay(1);
        *last = now();
        stats.paused += *last - stamp;
    }
}

#[inline]
unsafe fn measure_slice(
    ctx: *mut GBContext,
    mode: u32,
    row: &Row,
    i: u16,
    cursor: usize,
) -> (u32, bool, u32, i64, u32) {
    #[cfg(pc_sample)]
    super::gbrt::app::sample::begin();
    let begin = now();
    s3_step_cycles = 0;
    s3_halt_cycles = 0;
    let delta = play_slice(ctx, board_script(row.keys(i)));
    #[cfg(playout)]
    super::gbrt::app::timestamp(delta, begin);
    let before = board_cycles();
    let frame = (*ctx).frame_done != 0;
    if frame && mode == 0 {
        present(ctx)
    }
    let pack = board_cycles().wrapping_sub(before);
    let complete = now();
    #[cfg(playout)]
    super::gbrt::app::note_finish(complete);
    #[cfg(pc_sample)]
    super::gbrt::app::sample::end(cursor);
    let cost = (complete - begin) as u32;
    (delta, frame, pack, complete, cost)
}
