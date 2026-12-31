//! Emulation task only. Accumulate in PSRAM and export after timed replay.
//! Every nonempty CPU reservation ends once. A queued prefix is a subset
//! of these endings, and only a busy worker can contribute spin cycles.
use super::super::{s3_commit, s3_cpu, video_events, GBContext};
use super::{free, heap_caps_malloc, printf, sample, BARRIER_MAP};

pub(crate) const LEAVE: usize = 0;
pub(crate) const LIMIT: usize = 1;
pub(crate) const POLL: usize = 2;
pub(crate) const RETI: usize = 3;
pub(crate) const COUNTER: usize = 4;
pub(crate) const FOLD: usize = 5;
pub(crate) const STARTUP: usize = 6;
pub(crate) const OAM_READ: usize = 7;
pub(crate) const OAM_WRITE: usize = 8;
const READ: usize = 16;
const WRITE: usize = 160;
const OTHER: usize = 304;
const COUNT: usize = OTHER + 1;

pub(crate) fn bus(addr: u16, write: bool) -> usize {
    let base = if write { WRITE } else { READ };
    base + match addr {
        0xff00..=0xff7f => usize::from(addr - 0xff00),
        0xffff => 128,
        0x8000..=0x97ff => 129,
        0x9800..=0x9bff => 130,
        0x9c00..=0x9fff => 131,
        0xa000..=0xbfff => 132,
        0xfe00..=0xfe9f => 133,
        _ => 134,
    }
}

#[derive(Default)]
struct Counts {
    ends: u32,
    dots: u32,
    queued: u32,
    busy: u32,
    wait: u32,
    frames: u32,
    queued_frames: u32,
    last: u32,
    last_queued: u32,
}

static mut DATA: *mut Counts = core::ptr::null_mut();
static mut FRAME: u32 = 0;
static mut FRAMES: u32 = 0;
static mut SLICES: u32 = 0;

pub(super) unsafe fn start(count: usize) {
    assert_eq!(count, BARRIER_MAP.len());
    DATA = heap_caps_malloc(COUNT * core::mem::size_of::<Counts>(), (1 << 10) | (1 << 2)).cast();
    assert!(!DATA.is_null());
    DATA.write_bytes(0, COUNT);
}

pub(super) unsafe fn select(slice: usize) {
    let next = BARRIER_MAP[slice - 1];
    if next != 0 {
        SLICES += 1;
        FRAMES += u32::from(next != FRAME);
    }
    FRAME = next;
}

#[inline(never)]
pub(crate) unsafe fn commit(c: *mut GBContext, reason: usize) {
    if s3_cpu.owner != c || s3_cpu.span == (*c).safe_ticks || DATA.is_null() {
        s3_commit(c);
        return;
    }
    let dots = s3_cpu.span - (*c).safe_ticks;
    let queued = video_events::active();
    let before = video_events::blocked();
    s3_commit(c);
    let wait = video_events::blocked().wrapping_sub(before);
    let index = if FRAME == 0 { OTHER } else { reason };
    let row = &mut *DATA.add(index);
    row.ends += 1;
    row.dots += dots;
    row.frames += u32::from(row.last != FRAME);
    row.last = FRAME;
    if queued {
        row.queued += 1;
        row.queued_frames += u32::from(row.last_queued != FRAME);
        row.last_queued = FRAME;
        row.busy += u32::from(wait != 0);
        row.wait = row.wait.wrapping_add(wait);
    }
}

pub(super) unsafe fn report() {
    let mut crc = !0u32;
    let mut epochs = 0;
    let mut cycles = 0u32;
    for id in 0..COUNT {
        let r = &*DATA.add(id);
        if r.ends == 0 {
            continue;
        }
        epochs += r.queued;
        cycles = cycles.wrapping_add(r.wait);
        let data = [
            id as u32,
            r.ends,
            r.dots,
            r.queued,
            r.busy,
            r.wait,
            r.frames,
            r.queued_frames,
        ];
        let hex = sample::encode(&data, &mut crc);
        printf(b"BARRIER %s\n\0".as_ptr().cast(), hex.as_ptr());
    }
    let (_, _, _, _, total, blocked) = video_events::totals();
    assert_eq!((epochs, cycles), (total, blocked));
    printf(
        b"barrier_crc=%08x frames=%u slices=%u\n\0".as_ptr().cast(),
        !crc,
        FRAMES,
        SLICES,
    );
    free(DATA.cast());
    DATA = core::ptr::null_mut();
}
