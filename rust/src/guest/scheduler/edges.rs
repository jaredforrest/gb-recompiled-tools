// With mode 0 as the only STAT source, neither the OAM transition nor
// coincidence can wake HALT. A sprite or window can only delay HBlank.
// Round up to the first machine-cycle poll and let the PPU resolve stalls.
#[inline]
unsafe fn halt_to_hblank(c: *mut GBContext, p: *const GBPPU) -> Option<u32> {
    if (*p).stat & 0x78 != 8 || (*p).lcd_startup_phase != 0 || (*p).scanline >= 144 {
        return None;
    }
    if (*p).lcdc & 0x80 == 0 || !quiet_interval(c) || (*c).cycles != (*c).last_sync_cycles {
        return None;
    }
    let line = match (*p).mode {
        PPU_MODE_HBLANK if (*p).scanline < 143 => u32::from((*p).hblank_length),
        PPU_MODE_OAM => 0,
        _ => return None,
    };
    let earliest = line + 80 + 12 + u32::from((*p).scx & 7) + 160;
    Some((earliest.checked_sub((*p).mode_cycles)? + 3) & !3)
}

#[inline]
unsafe fn quiet_interval(c: *mut GBContext) -> bool {
    (*c).cgb_double_speed == 0
        && (*c).ime_pending == 0
        && (*c).hdma.cpu_stall_cycles == 0
        && (*c).control.bytes.single_step_mode == 0
        && (*c).ppu_trace_file.is_null()
        && (*c).trace_file.is_null()
        && !(*c).trace_entries_enabled
        && !gbrt_trace_enabled
        && gbrt_instruction_limit == 0
        && !gbrt_test_breakpoint_enabled
        && !gbrt_benchmark_fast_tick_enabled
        && !gbrt_force_eager_audio
        && !gbrt_force_scalar_timer
}

// Direct interrupt entry only inside a stable display mode. No device
// can request an IRQ or observe the two WRAM writes during these 20 dots.
// IF/IE stack aliases, DMA and edge crossings use the ordered bus path.
#[inline]
unsafe fn can_enter_irq(c: *mut GBContext) -> bool {
    let p = (*c).ppu.cast::<GBPPU>();
    if p.is_null() || (*c).config.model != GB_MODEL_DMG || !quiet_interval(c) {
        return false;
    }
    (*c).sp.wrapping_sub(0xc002) <= 0x1ffe
        && (*c).wram_bank == 1
        && !halt_has_pending_work(c)
        && (*c).cycles == (*c).last_sync_cycles
        && s3_cpu.owner != c
        && (*p).lcdc & 0x80 != 0
        && (*p).lcd_startup_phase == 0
        && within_display_mode(p, 20)
        && (u32::from((*p).visible_mode) == (*p).mode || (*p).mode == PPU_MODE_HBLANK)
}

#[inline]
unsafe fn enter_irq(c: *mut GBContext, pending: u8) {
    let bit = pending.trailing_zeros();
    let [lo, hi] = (*c).pc.to_le_bytes();
    (*c).sp -= 2;
    let stack = (*c).wram.add(usize::from((*c).sp - 0xc000));
    *stack.add(1) = hi;
    *stack = lo;
    *(*c).io.add(IRQ_FLAGS) &= !(1 << bit);
    (*c).pc = 0x40 + 8 * bit as u16;
    gb_tick(c, 20);
    (*c).control.bytes.stopped = 1;
}
