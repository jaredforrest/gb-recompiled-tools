//! One producer and one worker, one timestamped DMG interval in flight.
//! Worker owns the PPU, raster queue and LCD interrupt effects through
//! completion. No CPU bus access is allowed between publish and join.
use super::{ppu, state::GBContext};
use core::sync::atomic::{AtomicU32, Ordering::{AcqRel, Acquire, Relaxed, Release}};

const IDLE: u32 = 0;
const READY: u32 = 1;
const BUSY: u32 = 2;
static STATE: AtomicU32 = AtomicU32::new(IDLE);
static mut JOB: (*mut GBContext, u32, u32) = (core::ptr::null_mut(), 0, 0);
pub(crate) static mut PREFIX_DOTS: u64 = 0;
static mut REMOTE: u32 = 0;
static mut REMOTE_DOTS: u64 = 0;
static mut RECLAIMED: u32 = 0;
static mut WAIT: u64 = 0;

pub(super) unsafe fn publish(ctx: *mut GBContext) {
    let end = (*ctx).cycles;
    dispatch(ctx, end);
    (*ctx).last_sync_cycles = end;
}

pub(super) unsafe fn dispatch(ctx: *mut GBContext, end: u32) {
    JOB = (ctx, (*ctx).last_sync_cycles, end);
    STATE.store(READY, Release);
    super::gbrt::app::notify_raster();
}

unsafe fn advance(remote: bool) {
    let (ctx, start, end) = JOB;
    let dots = end.wrapping_sub(start);
    ppu::raster::PPU_OWNER = remote;
    ppu::ppu_tick((*ctx).ppu.cast(), ctx, dots);
    if remote {
        ppu::raster::finish();
        ppu::raster::PPU_OWNER = false;
        if (*ctx).cycles != end {
            PREFIX_DOTS += u64::from(dots);
        }
        REMOTE += 1;
        REMOTE_DOTS += u64::from(dots);
    } else {
        RECLAIMED += 1;
    }
}

pub(crate) unsafe fn consume() {
    if STATE
        .compare_exchange(READY, BUSY, Acquire, Relaxed)
        .is_ok()
    {
        advance(true);
        STATE.store(IDLE, Release);
    }
}

#[cfg(dual_probe)]
extern "C" {
    fn board_cycles() -> u32;
}

pub(super) unsafe fn join() {
    match STATE.compare_exchange(READY, IDLE, AcqRel, Acquire) {
        Ok(_) => advance(false),
        Err(IDLE) => (),
        Err(_) => {
            #[cfg(dual_probe)]
            let start = board_cycles();
            while STATE.load(Acquire) != IDLE {
                core::hint::spin_loop();
            }
            #[cfg(dual_probe)]
            {
                WAIT += u64::from(board_cycles().wrapping_sub(start));
            }
        }
    }
}

pub(crate) unsafe fn totals() -> (u32, u32, u64, u64) {
    (REMOTE, RECLAIMED, REMOTE_DOTS, WAIT)
}
