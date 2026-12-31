#[cfg(event_span)]
// The fixed-point IRQ is proven to end strictly within HBlank. With
// only HBlank STAT enabled the next observable edge is the next line's
// transfer completion. The normal PPU still resolves fetch stalls.
#[inline(always)]
unsafe fn next_halt_deadline(
    c: *mut GBContext,
    p: *const GBPPU,
    ticks: u32,
    start: u32,
    max: u32,
) -> Option<u32> {
    if *(*c).io.add(IRQ_ENABLE) & 2 == 0 || ticks & 3 != 0 {
        return None;
    }
    let deadline = halt_to_hblank(c, p)?;
    let remaining = max.saturating_sub((*c).cycles.wrapping_sub(start));
    if deadline <= ticks || max != 0 && remaining <= deadline {
        return None;
    }
    Some(deadline)
}

#[inline(always)]
unsafe fn advance_idle(c: *mut GBContext, ticks: u32, start: u32, max: u32) {
    #[cfg(event_span)]
    if let Some(end) = next_halt_deadline(c, (*c).ppu.cast(), ticks, start, max) {
        s3_halt_cycles = s3_halt_cycles.wrapping_add(end - ticks);
        s3_tick_devices(c, end);
        return;
    }
    s3_tick_devices(c, ticks);
    if (*c).frame_done == 0 && !irq_pending(c) {
        let wait = gb_halt_fast_forward_cycles(c, start, max);
        s3_halt_cycles = s3_halt_cycles.wrapping_add(wait);
        s3_tick_devices(c, wait);
    }
}
