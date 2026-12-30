//! DMG audio intervals form a bounded FIFO between synchronization points.
//! Only the CPU publishes jobs. The consumer owns the APU, PCM sink and
//! completed cursor while BUSY. The CPU joins before touching any of them.
use super::{audio, state::GBContext};
use core::sync::atomic::{AtomicU32, Ordering::*};

const CAPACITY: usize = 8;
const IDLE: u32 = 0;
const OFFER: u32 = 1;
const BUSY: u32 = 2;
static STATE: AtomicU32 = AtomicU32::new(IDLE);
static PUBLISHED: AtomicU32 = AtomicU32::new(0);
static mut DONE: usize = 0;
static mut REMOTE: u32 = 0;
static mut LOCAL: u32 = 0;
static mut DOTS: u64 = 0;

#[derive(Clone, Copy)]
struct Interval {
    apu: *mut core::ffi::c_void,
    div: u16,
    ticks: u32,
}
static mut QUEUE: [Interval; CAPACITY] = [Interval {
    apu: core::ptr::null_mut(),
    div: 0,
    ticks: 0,
}; CAPACITY];

#[inline(always)]
pub(super) fn pending() -> bool {
    PUBLISHED.load(Relaxed) != 0
}

pub(super) unsafe fn offer(ctx: *mut GBContext) {
    let mut index = PUBLISHED.load(Relaxed) as usize;
    if index == CAPACITY {
        finish();
        index = 0;
    }
    QUEUE[index] = Interval {
        apu: (*ctx).apu,
        div: (*ctx).audio_pending_old_div,
        ticks: (*ctx).audio_pending_cpu_cycles,
    };
    (*ctx).audio_pending_cpu_cycles = 0;
    (*ctx).audio_cycles_until_event = 0;
    PUBLISHED.store(index as u32 + 1, Release);
    if STATE.compare_exchange(IDLE, OFFER, AcqRel, Relaxed).is_ok() {
        super::gbrt::app::notify_raster();
    }
}

unsafe fn drain(remote: bool) {
    while DONE < PUBLISHED.load(Acquire) as usize {
        let job = QUEUE[DONE];
        audio::advance_interval(
            core::ptr::null_mut(),
            job.apu.cast(),
            job.div,
            job.ticks,
            false,
            0,
        );
        DONE += 1;
        if remote {
            DOTS += u64::from(job.ticks);
            REMOTE += 1;
        } else {
            LOCAL += 1;
        }
    }
}

pub(crate) unsafe fn consume() {
    if STATE
        .compare_exchange(OFFER, BUSY, Acquire, Relaxed)
        .is_ok()
    {
        drain(true);
        // An interval published just before release can also be collected
        // by the next offer or by finish. Never wait for a notification.
        STATE.store(IDLE, Release);
    }
}

#[inline]
pub(super) unsafe fn finish() {
    if !pending() {
        return;
    }
    let _ = STATE.compare_exchange(OFFER, IDLE, AcqRel, Acquire);
    while STATE.load(Acquire) != IDLE {
        core::hint::spin_loop();
    }
    drain(false);
    DONE = 0;
    PUBLISHED.store(0, Relaxed);
}

pub(crate) unsafe fn totals() -> (u32, u32, u64) {
    finish();
    (REMOTE, LOCAL, DOTS)
}
