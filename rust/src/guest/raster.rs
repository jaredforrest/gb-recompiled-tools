//! One producer, one pixel consumer. A row key is immutable from enqueue
//! until the next barrier. Finish before wrap, LCD reset, reusing a
//! queued key, direct strip use or presentation. Only one core ever owns the strip cache.
use super::{blit_tiles, render_transfer, saved_lines, LineResult, Surface};
use core::{
    ptr,
    sync::atomic::{AtomicU32, Ordering::{AcqRel, Acquire, Relaxed, Release}},
};

#[derive(Clone, Copy)]
struct Row {
    y: u8,
    scy: u8,
    left: u8,
    right: u8,
    background: bool,
    slot: u8,
}
// Slot zero refers to the saved line. Other slots hold private copies
// for a live key or multiple disjoint spans on one line. Each extra
// job consumes one slot, so the maximum queue length is 144 + EXTRA + CLIPS + FETCHES.
const EXTRA: usize = 12;
// SAFETY: LineKey is entirely integer fields and nested integer arrays, all valid when zero.
static mut SPANS: [super::LineKey; EXTRA] = unsafe { core::mem::zeroed() };
static mut USED: usize = 0;
#[cfg(clip_jobs)]
include!("raster_clips.rs");
#[cfg(not(clip_jobs))]
const CLIPS: usize = 0;
#[cfg(parallel_rows)]
include!("raster_fetch.rs");
#[cfg(not(parallel_rows))]
const FETCHES: usize = 0;
static mut ROWS: [Row; 144 + EXTRA + CLIPS + FETCHES] = [Row {
    y: 0,
    scy: 0,
    left: 0,
    right: 0,
    background: false,
    slot: 0,
}; 144 + EXTRA + CLIPS + FETCHES];
static mut OUTPUT: *mut u8 = ptr::null_mut();
static mut LEN: usize = 0;
// IDLE -> OFFER -> BUSY -> IDLE. Only the producer can revoke OFFER.
static STATE: AtomicU32 = AtomicU32::new(0);
const OFFER: u32 = 1;
const BUSY: u32 = 2;
const BATCH: usize = 16;
// Only the current PPU owner reads or changes this flag. The release
// and acquire on the PPU job transfer queue ownership with it.
#[cfg(any(ppu_worker, video_events))]
pub(crate) static mut PPU_OWNER: bool = false;
#[cfg(not(any(ppu_worker, video_events)))]
const PPU_OWNER: bool = false;
static mut END: usize = 0;
static mut DONE: usize = 0;
static mut REMOTE: u32 = 0;
static mut LOCAL: u32 = 0;

/// Return exclusive storage for the next immutable background span.
/// Never overwrite a queued key or a key needed for partial reuse.
/// On exhaustion the caller joins the worker before using the strip.
#[inline(always)]
pub(super) unsafe fn span_key(y: u8) -> Option<(*mut super::LineKey, u8)> {
    if y >= 144 {
        return None;
    }
    let line = (&raw mut saved_lines).cast::<LineResult>().add(y as usize);
    if (LEN == 0 || ROWS[LEN - 1].y != y) && (*line).dots == 0 && !(*line).partial {
        return Some((&raw mut (*line).key, 0));
    }
    if USED == EXTRA {
        return None;
    }
    let key = (&raw mut SPANS).cast::<super::LineKey>().add(USED);
    USED += 1;
    Some((key, USED as u8))
}

#[inline(always)]
pub(super) unsafe fn push(surface: Surface, left: u32, right: u32, background: bool) {
    enqueue(surface, left, right, background, 0);
}

#[inline(always)]
pub(super) unsafe fn enqueue(surface: Surface, left: u32, right: u32, background: bool, slot: u8) {
    let n = LEN;
    if n == 0 {
        OUTPUT = surface.pixels;
    }
    ROWS[n] = Row {
        y: surface.ly,
        scy: surface.scy,
        left: left as u8,
        right: right as u8,
        background,
        slot,
    };
    LEN = n + 1;
    #[cfg(all(raster_worker, row_stream))]
    if !PPU_OWNER { publish_batch(); }
    #[cfg(all(raster_worker, not(row_stream)))]
    if !PPU_OWNER && LEN % BATCH == BATCH / 2 && surface.ly < 134 && STATE.load(Acquire) == 0 {
        END = LEN;
        STATE.store(OFFER, Release);
        super::super::gbrt::app::notify_raster();
    }
}

include!("raster_draw.rs");

#[cfg(row_stream)]
include!("raster_stream.rs");
#[cfg(not(row_stream))]
pub(crate) unsafe fn consume() {
    if STATE
        .compare_exchange(OFFER, BUSY, Acquire, Relaxed)
        .is_ok()
    {
        #[cfg(dual_probe)]
        SENT.fetch_add((END - DONE) as u32, Relaxed);
        REMOTE += (END - DONE) as u32;
        #[cfg(dual_probe)]
        let start = board_cycles();
        draw(END);
        #[cfg(dual_probe)]
        WORK.fetch_add(board_cycles().wrapping_sub(start), Relaxed);
        STATE.store(0, Release);
    }
}

#[inline]
pub(crate) unsafe fn finish() {
    if LEN == 0 {
        return;
    }
    if STATE.load(Acquire) != 0 {
        #[cfg(dual_probe)]
        let start = board_cycles();
        let _ = STATE.compare_exchange(OFFER, 0, AcqRel, Acquire);
        while STATE.load(Acquire) != 0 {
            core::hint::spin_loop();
        }
        #[cfg(dual_probe)]
        { WAIT = WAIT.wrapping_add(board_cycles().wrapping_sub(start)); }
    }
    if LEN != DONE {
        let count = (LEN - DONE) as u32;
        if PPU_OWNER {
            REMOTE += count;
            #[cfg(dual_probe)]
            SENT.fetch_add(count, Relaxed);
        } else {
            LOCAL += count;
        }
        #[cfg(dual_probe)]
        let start = board_cycles();
        draw(LEN);
        #[cfg(dual_probe)]
        {
            let cost = board_cycles().wrapping_sub(start);
            if PPU_OWNER { WORK.fetch_add(cost, Relaxed); }
            else { DRAW = DRAW.wrapping_add(cost); }
        }
    }
    #[cfg(clip_jobs)]
    { CLIP_LEN = 0; }
    #[cfg(parallel_rows)]
    { FETCH_LEN = 0; }
    USED = 0;
    DONE = 0;
    LEN = 0;
}

pub(crate) unsafe fn totals() -> (u32, u32) {
    finish();
    (REMOTE, LOCAL)
}

#[cfg(dual_probe)]
include!("raster_metrics.rs");
#[cfg(test)]
include!("raster_tests.rs");
