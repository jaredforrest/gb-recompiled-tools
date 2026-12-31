//! One compiled reservation is an epoch. Only the producer owns SENT and
//! OFFSET. Each release publishes an immutable prefix. The worker owns
//! the display and DONE while BUSY. No live PPU state is read by the CPU
//! until a bus or execution barrier drains the epoch.
use super::super::ppu::{ppu_tick, ppu_write_register, raster};
use super::{s3_cpu, GBContext, GBPPU};
use core::sync::atomic::{AtomicU32, Ordering::{AcqRel, Acquire, Relaxed, Release}};

const STEP: u32 = if cfg!(long_events) { 6144 } else { 2048 };
const CAP: usize = 32;
const IDLE: u32 = 0;
const READY: u32 = 1;
const BUSY: u32 = 2;
static STATE: AtomicU32 = AtomicU32::new(IDLE);
static HIGH: AtomicU32 = AtomicU32::new(0);
static mut SENT: usize = 0;
static mut PHASE: u32 = 0;
static mut OFFSET: u32 = 0;
static mut DONE: usize = 0;
static mut IRQ: bool = false;
static mut REMOTE: u32 = 0;
static mut LOCAL: u32 = 0;
static mut DOTS: u64 = 0;
static mut WRITES: u32 = 0;
static mut EPOCHS: u32 = 0;
static mut BLOCKED: u32 = 0;
#[cfg(dual_probe)]
extern "C" {
    fn board_cycles() -> u32;
}

#[derive(Clone, Copy)]
struct Event {
    ctx: *mut GBContext,
    start: u32,
    end: u32,
    addr: u16,
    value: u8,
}
static mut EVENTS: [Event; CAP] = [Event {
    ctx: core::ptr::null_mut(),
    start: 0,
    end: 0,
    addr: 0,
    value: 0,
}; CAP];

#[inline(always)]
pub(super) unsafe fn active() -> bool {
    SENT != 0
}

#[inline(always)]
pub(super) unsafe fn advance(c: *mut GBContext) {
    let left = (*c).safe_ticks;
    let elapsed = s3_cpu.span.wrapping_sub(left);
    if elapsed >= OFFSET + STEP && left > STEP / 2 {
        offer(c, elapsed, 0, 0);
    }
}

#[inline]
pub(super) unsafe fn write(c: *mut GBContext, addr: u16, value: u8) -> bool {
    let elapsed = s3_cpu.span.wrapping_sub((*c).safe_ticks);
    if elapsed < 256 && !active() {
        return false;
    }
    offer(c, elapsed, addr, value)
}

#[inline(never)]
unsafe fn offer(c: *mut GBContext, elapsed: u32, addr: u16, value: u8) -> bool {
    if SENT == CAP || elapsed < OFFSET {
        return false;
    }
    if !active() {
        let p = (*c).ppu.cast::<GBPPU>();
        // The CPU window excludes DMA, timer, serial, interrupt delivery
        // and VBlank. An LCDC or STAT write always commits first.
        if s3_cpu.vram_safe
            || (*c).cycles != (*c).last_sync_cycles
            || (*p).lcdc & 128 == 0
            || (*p).scanline >= 143
            || (*p).lcd_startup_phase != 0
        {
            return false;
        }
        PHASE = (*p).mode_cycles
            + match (*p).mode {
                super::PPU_MODE_OAM => 0,
                super::PPU_MODE_DRAW => 80,
                super::PPU_MODE_HBLANK => 456 - u32::from((*p).hblank_length),
                _ => return false,
            };
        raster::finish();
        EPOCHS += 1;
    }
    // Never split a draw for speculative work. Only a real bus strobe
    // may interrupt a line, at its original timestamp.
    let elapsed = if addr == 0 {
        elapsed - (PHASE + elapsed) % 456
    } else {
        elapsed
    };
    let base = (*c).cycles;
    EVENTS[SENT] = Event {
        ctx: c,
        start: base.wrapping_add(OFFSET),
        end: base.wrapping_add(elapsed),
        addr,
        value,
    };
    SENT += 1;
    OFFSET = elapsed;
    HIGH.store(SENT as u32, Release);
    if STATE.compare_exchange(IDLE, READY, AcqRel, Relaxed).is_ok() {
        super::app::notify_raster();
    }
    true
}

// STAT can rise while masked. The bus cannot observe IF until join.
// Keep the worker off the CPU's interrupt byte even in that case.
pub(crate) unsafe fn request_stat() {
    IRQ = true;
}

unsafe fn drain(remote: bool) {
    raster::PPU_OWNER = remote;
    while DONE < HIGH.load(Acquire) as usize {
        let e = EVENTS[DONE];
        let dots = e.end.wrapping_sub(e.start);
        let p = (*e.ctx).ppu.cast();
        if dots != 0 {
            ppu_tick(p, e.ctx, dots);
        }
        if e.addr != 0 {
            ppu_write_register(p, e.ctx, e.addr, e.value);
            WRITES += 1;
        }
        if remote {
            REMOTE += 1;
            DOTS += u64::from(dots);
        } else {
            LOCAL += 1;
        }
        DONE += 1;
    }
    if remote {
        raster::finish();
        raster::PPU_OWNER = false;
    }
}

pub(crate) unsafe fn consume() {
    if STATE
        .compare_exchange(READY, BUSY, Acquire, Relaxed)
        .is_ok()
    {
        drain(true);
        STATE.store(IDLE, Release);
    }
}

#[inline(never)]
pub(super) unsafe fn join(c: *mut GBContext) {
    if STATE.compare_exchange(READY, IDLE, AcqRel, Acquire) == Err(BUSY) {
        #[cfg(dual_probe)]
        let start = board_cycles();
        while STATE.load(Acquire) != IDLE {
            core::hint::spin_loop();
        }
        #[cfg(dual_probe)]
        {
            BLOCKED = BLOCKED.wrapping_add(board_cycles().wrapping_sub(start));
        }
    }
    if IRQ {
        *(*c).io.add(15) |= 2;
        IRQ = false;
    }
    if DONE != SENT {
        drain(false);
    }
    (*c).last_sync_cycles = (*c).cycles.wrapping_add(OFFSET);
    DONE = 0;
    SENT = 0;
    OFFSET = 0;
    HIGH.store(0, Relaxed);
}

#[cfg(barrier_probe)]
pub(crate) unsafe fn blocked() -> u32 {
    BLOCKED
}

pub(crate) unsafe fn totals() -> (u32, u32, u64, u32, u32, u32) {
    (REMOTE, LOCAL, DOTS, WRITES, EPOCHS, BLOCKED)
}
