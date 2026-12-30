#[cfg(line_events)]
include!("ppu_line_events.rs");
#[inline(always)]
unsafe fn tick_oam(ppu: *mut GBPPU, ctx: *mut GBContext, mut cycles: u32) -> (u32, ScanlineStep) {
    if cycles >= 456
        && (*ppu).mode_cycles == 0
        && ((*ppu).scanline as i32) < 143
        && (*ppu).ly as i32 == (*ppu).scanline as i32
        && (*ppu).lcd_startup_phase == 0
        && (*ctx).config.model == GB_MODEL_DMG
        && (*ctx).ppu_trace_file.is_null()
        && (*ppu).stat as i32 & 0x78 == 0
        && !(*ppu).vblank_oam_irq_source
    {
        if ctx == tracked_video as *mut GBContext && line_objects.active as i32 != 0 {
            cycles = batch_oam_lines(ppu, ctx, cycles);
        }
        (*ppu).visible_mode = PPU_MODE_OAM as u8;
    }

    let phase;
    (cycles, phase) = oam_edges(ppu, ctx, cycles);
    if phase == ScanlineStep::Wait {
        return (cycles, phase);
    }
    let remaining_0: u32 = 80u32.wrapping_sub((*ppu).mode_cycles);
    let step_0: u32 = cycles.min(remaining_0);
    (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step_0);
    cycles = cycles.wrapping_sub(step_0);
    if (*ppu).mode_cycles < 80 {
        return (cycles, ScanlineStep::Wait);
    }
    start_draw(ppu, ctx, cycles)
}

#[inline(always)]
unsafe fn oam_edges(ppu: *mut GBPPU, ctx: *mut GBContext, mut cycles: u32) -> (u32, ScanlineStep) {
    let phase; // Cross both early OAM edges in one CPU update when
               // interrupts are masked and no observer can see dot 3.
    if (*ppu).visible_mode == PPU_MODE_HBLANK as u8
        && (*ppu).mode_cycles < 4
        && cycles >= 4 - (*ppu).mode_cycles
        && (*ppu).stat & (if cfg!(line_events) { 0x70 } else { 0x78 }) == 0
        && (*ctx).ppu_trace_file.is_null()
        && (*ctx).config.model == GB_MODEL_DMG
    {
        if (*ppu).stat_irq_mode != PPU_MODE_OAM as u8 {
            (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
            (*ppu).stat_irq_state = false;
        }
        (*ppu).visible_mode = PPU_MODE_OAM as u8;
        update_stat(ppu, ctx);
        phase = ScanlineStep::AdvanceOam;
        return (cycles, phase);
    }
    if (*ppu).visible_mode as i32 == PPU_MODE_HBLANK as i32 && (*ppu).mode_cycles < 4 {
        let next_event: u32 = if (*ppu).stat_irq_mode as i32 != PPU_MODE_OAM as i32 {
            3
        } else {
            4
        };
        let remaining: u32 = next_event.wrapping_sub((*ppu).mode_cycles);
        let step: u32 = cycles.min(remaining);
        (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step);
        cycles = cycles.wrapping_sub(step);
        if (*ppu).mode_cycles < next_event {
            phase = ScanlineStep::Wait;
        } else if (*ppu).mode_cycles == 3 && (*ppu).stat_irq_mode as i32 != PPU_MODE_OAM as i32 {
            (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
            check_stat_interrupt(
                ppu,
                ctx,
                b"oam-irq-early\0" as *const u8 as *const ::core::ffi::c_char,
            );
            phase = ScanlineStep::Wait;
        } else if (*ppu).mode_cycles == 4 {
            (*ppu).visible_mode = PPU_MODE_OAM as u8;
            update_stat(ppu, ctx);
            phase = ScanlineStep::Wait;
        } else {
            phase = ScanlineStep::AdvanceOam;
        }
    } else {
        phase = ScanlineStep::AdvanceOam;
    }
    (cycles, phase)
}

#[inline(always)]
unsafe fn start_draw(ppu: *mut GBPPU, ctx: *mut GBContext, mut cycles: u32) -> (u32, ScanlineStep) {
    let phase;
    (*ppu).mode = PPU_MODE_DRAW;
    (*ppu).stat_irq_mode = PPU_MODE_DRAW as u8;
    ppu_begin_dot_transfer(ppu, ctx);
    update_stat(ppu, ctx);
    check_stat_interrupt(
        ppu,
        ctx,
        b"oam->draw\0" as *const u8 as *const ::core::ffi::c_char,
    );
    let r: *mut LineResult =
        (&raw mut saved_lines as *mut LineResult).offset((*ppu).ly as isize) as *mut LineResult;
    (*r).partial = false;
    if cycles
        >= 166u32
            .wrapping_add((*ppu).draw_startup as u32)
            .wrapping_add(11u32.wrapping_mul((*ppu).visible_sprite_count as u32))
        && (*ctx).ppu_trace_file.is_null()
        && !(*ctx).vram.is_null()
        && (*ctx).config.model == GB_MODEL_DMG
    {
        (*ppu).mode_cycles = 3;
        (*ppu).visible_mode = PPU_MODE_DRAW as u8;
        update_stat(ppu, ctx);
        complete_row(ppu, ctx, r);
        cycles = cycles.wrapping_sub((*r).dots as u32);
        phase = ScanlineStep::FinishDraw;
    } else {
        (*r).partial = (*r).dots as i32 != 0
            && !(*r).window
            && (*r).key.count == 0
            && (*ppu).visible_sprite_count == 0
            && ctx == tracked_video as *mut GBContext;
        (*r).dots = 0;
        #[cfg(line_events)]
        if let Some(left) = straight_transfer(ppu, ctx, cycles) {
            return (left, ScanlineStep::FinishDraw);
        }
        phase = ScanlineStep::Wait;
    }
    (cycles, phase)
}
