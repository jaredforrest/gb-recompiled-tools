//! One producer, one pixel consumer. A row key is immutable from the end
//! of draw until the next scan. Finish before wrap, LCD reset, partial
//! strip use or presentation. Only one core ever owns the strip cache.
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
}
static mut ROWS: [Row; 144] = [Row {
    y: 0,
    scy: 0,
    left: 0,
    right: 0,
    background: false,
}; 144];
static mut OUTPUT: *mut u8 = ptr::null_mut();
static mut LEN: usize = 0;
// IDLE -> OFFER -> BUSY -> IDLE. Only the producer can revoke OFFER.
static STATE: AtomicU32 = AtomicU32::new(0);
const OFFER: u32 = 1;
const BUSY: u32 = 2;
const BATCH: usize = 32;
static mut END: usize = 0;
static mut DONE: usize = 0;
static mut REMOTE: u32 = 0;
static mut LOCAL: u32 = 0;

#[inline(always)]
pub(super) unsafe fn push(surface: Surface, left: u32, right: u32, background: bool) {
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
    };
    LEN = n + 1;
    #[cfg(raster_worker)]
    if LEN % BATCH == 0 && surface.ly < 136 && STATE.load(Acquire) == 0 {
        END = LEN;
        STATE.store(OFFER, Release);
        super::super::gbrt::app::notify_raster();
    }
}

#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn draw(end: usize) {
    for i in DONE..end {
        let row = ROWS[i];
        let y = row.y as usize;
        let line = (&raw const saved_lines).cast::<LineResult>().add(y);
        let key = &raw const (*line).key;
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
                0,
                160,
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
        REMOTE += (END - DONE) as u32;
        #[cfg(pc_sample)]
        let start = board_cycles();
        draw(END);
        #[cfg(pc_sample)]
        {
            WORKER += board_cycles().wrapping_sub(start);
        }
        STATE.store(0, Release);
    }
}

#[inline]
pub(crate) unsafe fn finish() {
    if LEN == 0 {
        return;
    }
    if STATE.load(Acquire) != 0 {
        #[cfg(pc_sample)]
        let start = board_cycles();
        let _ = STATE.compare_exchange(OFFER, 0, AcqRel, Acquire);
        while STATE.load(Acquire) != 0 {
            core::hint::spin_loop();
        }
        #[cfg(pc_sample)]
        {
            WAIT += board_cycles().wrapping_sub(start);
        }
    }
    if LEN != DONE {
        LOCAL += (LEN - DONE) as u32;
        #[cfg(pc_sample)]
        let start = board_cycles();
        draw(LEN);
        #[cfg(pc_sample)]
        {
            DRAW += board_cycles().wrapping_sub(start);
        }
    }
    DONE = 0;
    LEN = 0;
}

pub(crate) unsafe fn totals() -> (u32, u32) {
    finish();
    (REMOTE, LOCAL)
}

// Each core writes only its own counters. A completed slice has joined
// every worker job, so the producer can take and reset both sets here.
#[cfg(pc_sample)]
pub(super) static mut PARTIAL: u32 = 0;
#[cfg(pc_sample)]
static mut WAIT: u32 = 0;
#[cfg(pc_sample)]
static mut DRAW: u32 = 0;
#[cfg(pc_sample)]
static mut WORKER: u32 = 0;
#[cfg(pc_sample)]
static mut PREV: (u32, u32) = (0, 0);
#[cfg(pc_sample)]
extern "C" {
    fn board_cycles() -> u32;
}
#[cfg(pc_sample)]
pub(crate) unsafe fn metrics() -> [u32; 5] {
    let n = (REMOTE - PREV.0) | ((LOCAL - PREV.1) << 16);
    let v = [n, PARTIAL, WAIT, DRAW, WORKER];
    PREV = (REMOTE, LOCAL);
    PARTIAL = 0;
    WAIT = 0;
    DRAW = 0;
    WORKER = 0;
    v
}
