#[no_mangle]
pub unsafe extern "C" fn ppu_cycles_until_next_event(
    ppu: *const GBPPU,
    ctx: *const GBContext,
) -> u32 {
    if ppu.is_null() || (*ppu).lcdc as i32 & 0x80 == 0 {
        return u32::MAX;
    }
    match (*ppu).mode {
        PPU_MODE_OAM => {
            if (*ppu).visible_mode as i32 == PPU_MODE_HBLANK as i32 && (*ppu).mode_cycles < 4 {
                let target: u32 = if (*ppu).stat_irq_mode as i32 != PPU_MODE_OAM as i32 {
                    3
                } else {
                    4
                };
                return target.wrapping_sub((*ppu).mode_cycles);
            }
            return if (*ppu).mode_cycles < 80 {
                80u32.wrapping_sub((*ppu).mode_cycles)
            } else {
                0
            };
        }
        PPU_MODE_DRAW => return 1,
        PPU_MODE_HBLANK => return hblank_countdown(ppu, ctx),
        PPU_MODE_VBLANK => {
            let mut target_1: u32 = 456;
            if (*ppu).scanline as u32 == 153 && (*ppu).mode_cycles < 4 {
                target_1 = 4;
            }
            return if (*ppu).mode_cycles < target_1 {
                target_1.wrapping_sub((*ppu).mode_cycles)
            } else {
                0
            };
        }
        _ => return 0,
    };
}

#[inline(always)]
unsafe fn hblank_countdown(ppu: *const GBPPU, ctx: *const GBContext) -> u32 {
    if (*ppu).visible_mode as i32 == PPU_MODE_DRAW as i32 && (*ppu).mode_cycles < 1 {
        return 1u32.wrapping_sub((*ppu).mode_cycles);
    }
    if (*ppu).lcd_startup_phase as i32 == LCD_STARTUP_MODE0 as i32 {
        return if (*ppu).mode_cycles < 83 {
            83u32.wrapping_sub((*ppu).mode_cycles)
        } else {
            0
        };
    }
    hblank_deadline(ppu, ctx)
        .0
        .saturating_sub((*ppu).mode_cycles)
}

#[inline(always)]
unsafe fn hblank_deadline(ppu: *const GBPPU, ctx: *const GBContext) -> (u32, bool, bool) {
    let entering_vblank: bool = ((*ppu).scanline as u32).wrapping_add(1) == 144;
    let early_oam_edge: bool = (*ppu).lcd_startup_phase as i32 == LCD_STARTUP_NONE as i32
        && !entering_vblank
        && (*ppu).hblank_length as u32 > 0
        && (*ppu).mode_cycles < ((*ppu).hblank_length as u32).wrapping_sub(1);
    let cgb_vblank_oam_edge: bool = entering_vblank as i32 != 0
        && ppu_is_cgb_hardware(ctx) as i32 != 0
        && (*ppu).hblank_length as u32 >= 4
        && (*ppu).mode_cycles < ((*ppu).hblank_length as u32).wrapping_sub(4);
    let mut target_0: u32 = (*ppu).hblank_length as u32;
    if early_oam_edge as i32 != 0 && ((*ppu).hblank_length as u32).wrapping_sub(1) < target_0 {
        target_0 = ((*ppu).hblank_length as u32).wrapping_sub(1) as u32;
    }
    if cgb_vblank_oam_edge as i32 != 0 && ((*ppu).hblank_length as u32).wrapping_sub(4) < target_0 {
        target_0 = ((*ppu).hblank_length as u32).wrapping_sub(4) as u32;
    }
    (target_0, early_oam_edge, cgb_vblank_oam_edge)
}
#[no_mangle]
pub unsafe extern "C" fn ppu_frame_ready(ppu: *mut GBPPU) -> bool {
    return (*ppu).frame_ready;
}
#[no_mangle]
pub unsafe extern "C" fn ppu_clear_frame_ready(ppu: *mut GBPPU) {
    (*ppu).frame_ready = false;
}
#[no_mangle]
pub unsafe extern "C" fn ppu_get_framebuffer(ppu: *mut GBPPU) -> *const u32 {
    return ::core::ptr::null::<u32>();
}
#[no_mangle]
pub unsafe extern "C" fn ppu_get_dmg_shade_rgb(shade: u8) -> u32 {
    return rgb555_to_rgba(dmg_palette_rgb555[(shade as u32 & 3) as usize]);
}
