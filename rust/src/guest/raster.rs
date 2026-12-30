//! One producer, one pixel consumer. A row key is immutable from enqueue
//! until the next barrier. Finish before wrap, LCD reset, reusing a
//! queued key, direct strip use or presentation. Only one core ever owns the strip cache.
use super::{blit_tiles, render_transfer, saved_lines, LineResult, Surface};
use core::{
    ptr,
    sync::atomic::{AtomicU32, Ordering::*},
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
// job consumes one slot, so the maximum queue length is 144 + EXTRA + CLIPS.
const EXTRA: usize = 12;
static mut SPANS: [super::LineKey; EXTRA] = unsafe { core::mem::zeroed() };
static mut USED: usize = 0;
#[cfg(clip_jobs)]
include!("raster_clips.rs");
#[cfg(not(clip_jobs))]
const CLIPS: usize = 0;
static mut ROWS: [Row; 144 + EXTRA + CLIPS] = [Row {
    y: 0,
    scy: 0,
    left: 0,
    right: 0,
    background: false,
    slot: 0,
}; 144 + EXTRA + CLIPS];
static mut OUTPUT: *mut u8 = ptr::null_mut();
static mut LEN: usize = 0;
// IDLE -> OFFER -> BUSY -> IDLE. Only the producer can revoke OFFER.
static STATE: AtomicU32 = AtomicU32::new(0);
const OFFER: u32 = 1;
const BUSY: u32 = 2;
const BATCH: usize = 16;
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
    #[cfg(raster_worker)]
    if LEN % BATCH == BATCH / 2 && surface.ly < 134 && STATE.load(Acquire) == 0 {
        END = LEN;
        STATE.store(OFFER, Release);
        super::super::gbrt::app::notify_raster();
    }
}

#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn draw(end: usize) {
    #[cfg(floor_probe)]
    if super::super::gbrt::app::stage() < 2 { DONE = end; return; }
    for i in DONE..end {
        let row = ROWS[i];
        #[cfg(clip_jobs)]
        if usize::from(row.slot) > EXTRA {
            paint_clip(row);
            continue;
        }
        let y = row.y as usize;
        let line = (&raw const saved_lines).cast::<LineResult>().add(y);
        let key = if row.slot == 0 {
            &raw const (*line).key
        } else {
            (&raw const SPANS).cast::<super::LineKey>().add(usize::from(row.slot - 1))
        };
        let surface = Surface {
            pixels: OUTPUT,
            ly: row.y,
            scy: row.scy,
            bgp: (*key).bgp,
        };
        if row.background {
            blit_tiles(
                surface,
                (&raw const (*key).data).cast(),
                y as u32 * 160,
                u32::from((*key).scx & 7),
                160,
                u32::from(row.left),
                u32::from(row.right),
            );
        } else {
            // The pixel-only specialization has no access to live CPU or PPU state.
            render_transfer::<false, true>(
                surface,
                ptr::null_mut(),
                ptr::null(),
                key,
                row.left.into(),
                row.right.into(),
            );
        }
    }
    DONE = end;
}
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
        LOCAL += (LEN - DONE) as u32;
        #[cfg(dual_probe)]
        let start = board_cycles();
        draw(LEN);
        #[cfg(dual_probe)]
        { DRAW = DRAW.wrapping_add(board_cycles().wrapping_sub(start)); }
    }
    #[cfg(clip_jobs)]
    { CLIP_LEN = 0; }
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
