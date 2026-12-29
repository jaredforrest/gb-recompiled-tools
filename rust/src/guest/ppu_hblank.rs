#[inline(always)]
unsafe fn tick_hblank(ppu: *mut GBPPU, ctx: *mut GBContext, mut cycles: u32) -> u32 {
    if (*ppu).visible_mode as i32 == PPU_MODE_DRAW as i32 && (*ppu).mode_cycles < 1 {
        let step_2: u32 = if cycles > 0 { 1 } else { 0 };
        (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step_2);
        cycles = cycles.wrapping_sub(step_2);
        if !((*ppu).mode_cycles < 1) {
            (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
            update_stat(ppu, ctx);
        }
    } else if (*ppu).lcd_startup_phase as i32 == LCD_STARTUP_MODE0 as i32 {
        let remaining_1: u32 = 83u32.wrapping_sub((*ppu).mode_cycles);
        let step_3: u32 = cycles.min(remaining_1);
        (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step_3);
        cycles = cycles.wrapping_sub(step_3);
        if !((*ppu).mode_cycles < 83) {
            (*ppu).mode = PPU_MODE_DRAW;
            (*ppu).visible_mode = PPU_MODE_DRAW as u8;
            (*ppu).stat_irq_mode = PPU_MODE_DRAW as u8;
            (*ppu).mode_cycles = 0;
            (*ppu).lcd_startup_phase = LCD_STARTUP_DRAW as u8;
            ppu_begin_dot_transfer(ppu, ctx);
            saved_lines[(*ppu).ly as usize].dots = 0;
            saved_lines[(*ppu).ly as usize].partial = false;
            update_stat(ppu, ctx);
            check_stat_interrupt(
                ppu,
                ctx,
                b"lcd-startup-draw\0" as *const u8 as *const ::core::ffi::c_char,
            );
        }
    } else {
        cycles = advance_hblank(ppu, ctx, cycles);
    }
    cycles
}

#[inline(always)]
unsafe fn advance_hblank(ppu: *mut GBPPU, ctx: *mut GBContext, mut cycles: u32) -> u32 {
    let (next_event_0, early_oam_edge, cgb_vblank_oam_edge) = hblank_deadline(ppu, ctx);
    if (*ppu).mode_cycles < next_event_0 {
        let remaining_2: u32 = next_event_0.wrapping_sub((*ppu).mode_cycles);
        let step_4: u32 = cycles.min(remaining_2);
        (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step_4);
        cycles = cycles.wrapping_sub(step_4);
        if (*ppu).mode_cycles < next_event_0 {
            return cycles;
        }
    }
    hblank_edge(ppu, ctx, early_oam_edge, cgb_vblank_oam_edge);
    cycles
}

#[inline(always)]
unsafe fn hblank_edge(
    ppu: *mut GBPPU,
    ctx: *mut GBContext,
    early_oam_edge: bool,
    cgb_vblank_oam_edge: bool,
) {
    if early_oam_edge as i32 != 0
        && (*ppu).mode_cycles == ((*ppu).hblank_length as u32).wrapping_sub(1)
    {
        (*ppu).ly = ((*ppu).scanline as u32).wrapping_add(1) as u8;
        update_stat_deferring_lyc_rise(ppu, ctx);
        (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
        check_stat_interrupt(
            ppu,
            ctx,
            b"oam-irq-early\0" as *const u8 as *const ::core::ffi::c_char,
        );
    } else if cgb_vblank_oam_edge as i32 != 0
        && (*ppu).mode_cycles == ((*ppu).hblank_length as u32).wrapping_sub(4)
    {
        (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
        check_stat_interrupt(
            ppu,
            ctx,
            b"vblank-oam-cgb-early\0" as *const u8 as *const ::core::ffi::c_char,
        );
    } else {
        next_scanline(ppu, ctx);
    }
}

#[inline(always)]
unsafe fn next_scanline(ppu: *mut GBPPU, ctx: *mut GBContext) {
    (*ppu).mode_cycles = 0;
    (*ppu).scanline = (*ppu).scanline.wrapping_add(1);
    (*ppu).ly = (*ppu).scanline;
    if (*ppu).lcd_startup_phase as i32 == LCD_STARTUP_HBLANK as i32 {
        (*ppu).mode = PPU_MODE_OAM;
        (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
        (*ppu).stat_irq_mode = PPU_MODE_HBLANK as u8;
        (*ppu).lcd_startup_phase = LCD_STARTUP_NONE as i32 as u8;
        update_stat_deferring_lyc_rise(ppu, ctx);
        check_stat_interrupt(
            ppu,
            ctx,
            b"lcd-startup-line1\0" as *const u8 as *const ::core::ffi::c_char,
        );
    } else {
        set_next_mode(ppu, ctx);
    }
}

#[inline(always)]
unsafe fn set_next_mode(ppu: *mut GBPPU, ctx: *mut GBContext) {
    if (*ppu).ly as i32 >= 144 {
        (*ppu).mode = PPU_MODE_VBLANK;
        (*ppu).visible_mode = PPU_MODE_VBLANK as u8;
        (*ppu).stat_irq_mode = PPU_MODE_VBLANK as u8;
        (*ppu).vblank_oam_irq_source = !ppu_is_cgb_hardware(ctx);
        if !(*ppu).frame_ready {
            convert_to_rgb(ppu);
            (*ppu).frame_ready = true;
            (*ctx).frame_done = 1;
        }
        let ref mut fresh0 = *(*ctx).io.add(0xf);
        *fresh0 = (*fresh0 as i32 | 0x1) as u8;
    } else {
        (*ppu).mode = PPU_MODE_OAM;
        (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
        if (*ppu).stat_irq_mode as i32 != PPU_MODE_OAM as i32 {
            (*ppu).stat_irq_mode = PPU_MODE_HBLANK as u8;
        }
    }
    if (*ppu).mode == PPU_MODE_OAM && (*ppu).visible_mode as i32 == PPU_MODE_HBLANK as i32 {
        update_stat_deferring_lyc_rise(ppu, ctx);
    } else {
        update_stat(ppu, ctx);
    }
    check_stat_interrupt(
        ppu,
        ctx,
        b"hblank->next\0" as *const u8 as *const ::core::ffi::c_char,
    );
    if (*ppu).vblank_oam_irq_source {
        (*ppu).vblank_oam_irq_source = false;
        check_stat_interrupt(
            ppu,
            ctx,
            b"vblank-oam-dmg-end\0" as *const u8 as *const ::core::ffi::c_char,
        );
    }
}
