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
        && can_batch_stat(ppu, ctx)
        && !(*ppu).vblank_oam_irq_source
    {
        if ctx == tracked_video as *mut GBContext && line_objects.active as i32 != 0 {
            cycles = if cfg!(latched_stat) && (*ppu).stat & 8 != 0 {
                latched_lines(ppu, ctx, cycles)
            } else {
                batch_oam_lines(ppu, ctx, cycles)
            };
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

// STAT is level-sensitive at the source and latched in IF on a rising
// edge. During a single PPU call there is no CPU observer to clear IF.
// Only batch interior lines after the first HBlank has set the latch.
// Leave the last line to normal processing for the exact final mode.
#[inline(always)]
unsafe fn can_batch_stat(p: *const GBPPU, c: *const GBContext) -> bool {
    let sources = (*p).stat & 0x78;
    sources == 0 || (cfg!(latched_stat) && sources == 8
        && *(*c).io.add(15) & 2 != 0
        && (*p).stat_irq_mode == PPU_MODE_OAM as u8 && !(*p).stat_irq_state)
}

// Use the original line cache and dirty decisions. A background-only
// shortcut can overmark a line that complete_row would have reused.
#[inline(always)]
unsafe fn latched_lines(p: *mut GBPPU, c: *mut GBContext, mut dots: u32) -> u32 {
    if (*c).vram.is_null() { return dots; }
    while dots >= 912 && (*p).scanline < 142 {
        ppu_begin_dot_transfer(p, c);
        let line = &raw mut saved_lines[usize::from((*p).ly)];
        (*line).partial = false;
        (*p).mode_cycles = 3;
        complete_row(p, c, line);
        (*p).window_line = (*p).window_line.wrapping_add(u8::from((*p).window_rendered_line));
        (*p).mode_cycles = 0;
        (*p).scanline += 1;
        (*p).ly = (*p).scanline;
        dots -= 456;
    }
    dots
}
