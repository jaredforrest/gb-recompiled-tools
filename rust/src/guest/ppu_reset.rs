#[no_mangle]
pub unsafe extern "C" fn ppu_init(ppu: *mut GBPPU) {
    ink_refresh();
    memset(
        ppu as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBPPU>() as usize,
    );
    ppu_reset(ppu, ::core::ptr::null::<GBContext>());
}
#[no_mangle]
pub unsafe extern "C" fn ppu_reset(ppu: *mut GBPPU, ctx: *const GBContext) {
    s3_invalidate_lines();
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    let cgb_compat_mode: bool = ppu_is_cgb_compat_mode(ctx);
    memset(
        &raw mut (*ppu).framebuffer as *mut u8 as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[u8; 23040]>() as usize,
    );
    (*ppu).lcdc = 0x91;
    (*ppu).stat = 0x81;
    (*ppu).scy = 0;
    (*ppu).scx = 0;
    (*ppu).ly = 145;
    (*ppu).scanline = 145;
    (*ppu).lyc = 0;
    (*ppu).dma = (if !ctx.is_null() && (*ctx).config.model == GB_MODEL_CGB {
        0
    } else {
        0xff
    }) as u8;
    (*ppu).bgp = 0xfc;
    (*ppu).obp0 = 0xff;
    (*ppu).obp1 = 0xff;
    (*ppu).wy = 0;
    (*ppu).wx = 0;
    (*ppu).bgpi = 0xc0;
    (*ppu).obpi = 0xc0;
    (*ppu).opri = (if cgb_mode as i32 != 0 { 0 } else { 1 }) as u8;
    latch_scanline_registers(ppu);
    reset_scanline(ppu);
    let palette = match (cgb_mode, cgb_compat_mode) {
        (true, _) => PaletteMode::Color,
        (_, true) => PaletteMode::Compatibility,
        _ => PaletteMode::Mono,
    };
    reset_palettes(ppu, ctx, palette);
    sync_lcd_registers(ppu, ctx);
}
#[inline(always)]
unsafe fn reset_scanline(ppu: *mut GBPPU) {
    (*ppu).stat_irq_state = false;
    (*ppu).mode = PPU_MODE_VBLANK;
    (*ppu).visible_mode = PPU_MODE_VBLANK as u8;
    (*ppu).stat_irq_mode = PPU_MODE_VBLANK as u8;
    (*ppu).vblank_oam_irq_source = false;
    (*ppu).lcd_startup_phase = LCD_STARTUP_NONE as u8;
    (*ppu).mode_cycles = 4;
    (*ppu).mode3_length = 172;
    (*ppu).hblank_length = 204;
    (*ppu).draw_x = 0;
    (*ppu).draw_startup = 0;
    (*ppu).draw_stall = 0;
    (*ppu).visible_sprite_count = 0;
    (*ppu).line_sprite_height = 8;
    (*ppu).fetched_sprite_mask = 0;
    (*ppu).considered_bg_tiles = 0;
    (*ppu).window_line = 0;
    (*ppu).window_triggered = false;
    (*ppu).window_y_triggered = false;
    (*ppu).window_active_line = false;
    (*ppu).window_rendered_line = false;
    (*ppu).window_pixel_x = 0;
    (*ppu).frame_ready = false;
}

enum PaletteMode {
    Color,
    Compatibility,
    Mono,
}

#[inline(always)]
unsafe fn reset_palettes(ppu: *mut GBPPU, ctx: *const GBContext, mode: PaletteMode) {
    if matches!(mode, PaletteMode::Color) {
        ppu_fill_palette_ram(&raw mut (*ppu).bg_palette_ram as *mut u8, 0x7fff);
        ppu_fill_palette_ram(&raw mut (*ppu).obj_palette_ram as *mut u8, 0x7fff);
    } else if matches!(mode, PaletteMode::Compatibility) {
        ppu_load_compatibility_palettes(ppu, ctx);
    } else {
        memset(
            &raw mut (*ppu).bg_palette_ram as *mut u8 as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[u8; 64]>() as usize,
        );
        memset(
            &raw mut (*ppu).obj_palette_ram as *mut u8 as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[u8; 64]>() as usize,
        );
    }
}

#[inline(always)]
unsafe fn sync_lcd_registers(ppu: *mut GBPPU, ctx: *const GBContext) {
    if !ctx.is_null() {
        let mutable_ctx: *mut GBContext = ctx as *mut GBContext;
        *(*mutable_ctx).io.add(0x40) = (*ppu).lcdc;
        *(*mutable_ctx).io.add(0x41) = (*ppu).stat;
        *(*mutable_ctx).io.add(0x42) = (*ppu).scy;
        *(*mutable_ctx).io.add(0x43) = (*ppu).scx;
        *(*mutable_ctx).io.add(0x44) = (*ppu).ly;
        *(*mutable_ctx).io.add(0x45) = (*ppu).lyc;
        *(*mutable_ctx).io.add(0x46) = (*ppu).dma;
        *(*mutable_ctx).io.add(0x47) = (*ppu).bgp;
        *(*mutable_ctx).io.add(0x48) = (*ppu).obp0;
        *(*mutable_ctx).io.add(0x49) = (*ppu).obp1;
        *(*mutable_ctx).io.add(0x4a) = (*ppu).wy;
        *(*mutable_ctx).io.add(0x4b) = (*ppu).wx;
        *(*mutable_ctx).io.add(0x68) = ((*ppu).bgpi as i32 | 0x40) as u8;
        *(*mutable_ctx).io.add(0x6a) = ((*ppu).obpi as i32 | 0x40) as u8;
        *(*mutable_ctx).io.add(0x6c) = (0xfe | (*ppu).opri as i32 & 0x1) as u8;
    }
}
