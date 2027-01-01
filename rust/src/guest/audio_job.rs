//! Transfer exclusive APU ownership for one already reserved DMG interval.
//! The producer can keep collecting the next interval, but joins before
//! register access, DIV reset, end of slice or another submission.
use super::{audio, state::GBContext};
use core::sync::atomic::{AtomicU32, Ordering::{AcqRel, Acquire, Relaxed, Release}};

const OFFER: u32 = 1;
const BUSY: u32 = 2;
static STATE: AtomicU32 = AtomicU32::new(0);
static mut PENDING: bool = false;
static mut JOB: (*mut core::ffi::c_void, u16, u32) = (core::ptr::null_mut(), 0, 0);
static mut REMOTE: u32 = 0;
static mut LOCAL: u32 = 0;
static mut DOTS: u64 = 0;

#[inline(always)]
pub(super) unsafe fn pending() -> bool {
    PENDING
}

pub(super) unsafe fn offer(ctx: *mut GBContext) {
    finish();
    JOB = (
        (*ctx).apu,
        (*ctx).audio_pending_old_div,
        (*ctx).audio_pending_cpu_cycles,
    );
    (*ctx).audio_pending_cpu_cycles = 0;
    (*ctx).audio_cycles_until_event = 0;
    PENDING = true;
    STATE.store(OFFER, Release);
    super::gbrt::app::notify_raster();
}

unsafe fn render() {
    let (apu, div, cycles) = JOB;
    audio::advance_interval(core::ptr::null_mut(), apu.cast(), div, cycles, (false, 0));
}

pub(crate) unsafe fn consume() {
    if STATE
        .compare_exchange(OFFER, BUSY, Acquire, Relaxed)
        .is_ok()
    {
        render();
        REMOTE += 1;
        DOTS += u64::from(JOB.2);
        STATE.store(0, Release);
    }
}

#[inline]
pub(super) unsafe fn finish() {
    if !PENDING {
        return;
    }
    if STATE.compare_exchange(OFFER, 0, AcqRel, Acquire).is_ok() {
        render();
        LOCAL += 1;
    } else {
        while STATE.load(Acquire) != 0 {
            core::hint::spin_loop()
        }
    }
    PENDING = false;
}

pub(crate) unsafe fn totals() -> (u32, u32, u64) {
    finish();
    (REMOTE, LOCAL, DOTS)
}
