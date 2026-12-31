// Producer-local scheduling state. This clock controls only when immutable
// work is offered. It never participates in a guest deadline or interrupt.
static mut START_CYCLE: u32 = 0;
static mut URGENT_BATCHES: u32 = 0;
static mut RELAXED_BATCHES: u32 = 0;

#[cfg(all(target_arch = "xtensa", not(dual_probe)))]
extern "C" {
    fn board_cycles() -> u32;
}

#[inline(always)]
pub(crate) unsafe fn begin_slice() {
    #[cfg(target_arch = "xtensa")]
    {
        START_CYCLE = board_cycles();
    }
    #[cfg(not(target_arch = "xtensa"))]
    {
        START_CYCLE = 0;
    }
}

#[inline]
fn behind(elapsed: u32, ly: u8) -> bool {
    // 600,000 cycles at 40 MHz. Leave 60,000 for the tail and VBlank.
    elapsed > (u32::from(ly) + 1) * 3750
}

#[inline(always)]
unsafe fn release_due() -> bool {
    if LEN & 3 != 0 {
        return false;
    }
    let y = ROWS[LEN - 1].y;
    #[cfg(target_arch = "xtensa")]
    let elapsed = board_cycles().wrapping_sub(START_CYCLE);
    // Deterministically cover both publication patterns during host tests.
    #[cfg(not(target_arch = "xtensa"))]
    let elapsed = if y & 16 == 0 { 0 } else { 600_000 };
    if behind(elapsed, y) || y >= 136 {
        URGENT_BATCHES += 1;
        return true;
    }
    if LEN & 15 != 0 {
        return false;
    }
    RELAXED_BATCHES += 1;
    true
}

pub(crate) unsafe fn batches() -> (u32, u32) {
    (URGENT_BATCHES, RELAXED_BATCHES)
}
