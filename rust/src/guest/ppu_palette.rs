unsafe extern "C" fn ppu_is_cgb_mode(ctx: *const GBContext) -> bool {
    return !ctx.is_null()
        && (*ctx).config.model == GB_MODEL_CGB
        && !(*ctx).config.cgb_compatibility_mode;
}
unsafe extern "C" fn ppu_is_cgb_compat_mode(ctx: *const GBContext) -> bool {
    return !ctx.is_null()
        && (*ctx).config.model == GB_MODEL_CGB
        && (*ctx).config.cgb_compatibility_mode as i32 != 0;
}
unsafe extern "C" fn ppu_is_cgb_hardware(ctx: *const GBContext) -> bool {
    return !ctx.is_null() && (*ctx).config.model == GB_MODEL_CGB;
}
unsafe extern "C" fn rgb555_to_rgba(color: u16) -> u32 {
    let r: u8 = ((color as i32 >> 0 & 0x1f) * 255 / 31) as u8;
    let g: u8 = ((color as i32 >> 5 & 0x1f) * 255 / 31) as u8;
    let b: u8 = ((color as i32 >> 10 & 0x1f) * 255 / 31) as u8;
    return 0xff000000u32 | (r as u32) << 16 | (g as u32) << 8 | b as u32;
}
fn apply_palette(color: u8, palette: u8) -> u8 {
    return (palette as i32 >> color as i32 * 2 & 0x3) as u8;
}
unsafe extern "C" fn vram_read_bank(ctx: *const GBContext, bank: u8, addr: u16) -> u8 {
    if ctx.is_null() || (*ctx).vram.is_null() || (addr as i32) < 0x8000 || addr as i32 > 0x9fff {
        return 0xff;
    }
    return *(*ctx)
        .vram
        .offset((bank as i32 * 0x2000 + (addr as i32 - 0x8000)) as isize);
}
fn get_tile_data_addr(lcdc: u8, tile_idx: u8, is_obj: bool) -> u16 {
    if is_obj as i32 != 0 || lcdc as i32 & 0x10 != 0 {
        return (0x8000 + tile_idx as i32 * 16) as u16;
    }
    return (0x9000 + tile_idx as i8 as i32 * 16) as u16;
}
fn get_bg_tilemap_addr(lcdc: u8) -> u16 {
    return (if lcdc as i32 & 0x8 != 0 {
        0x9c00
    } else {
        0x9800
    }) as u16;
}
fn get_window_tilemap_addr(lcdc: u8) -> u16 {
    return (if lcdc as i32 & 0x40 != 0 {
        0x9c00
    } else {
        0x9800
    }) as u16;
}
unsafe extern "C" fn compat_license_is_nintendo(ctx: *const GBContext) -> bool {
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size <= 0x145 {
        return false;
    }
    if *(*ctx).rom.add(0x14b) as i32 == 0x1 {
        return true;
    }
    return *(*ctx).rom.add(0x14b) as i32 == 0x33
        && *(*ctx).rom.add(0x144) as i32 == '0' as i32
        && *(*ctx).rom.add(0x145) as i32 == '1' as i32;
}
unsafe extern "C" fn compat_title_checksum(ctx: *const GBContext) -> u8 {
    let mut checksum: u8 = 0;
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size <= 0x143 {
        return 0;
    }
    let mut i: usize = 0;
    while i < 16 {
        checksum = (checksum as i32
            + *(*ctx).rom.offset(0x134usize.wrapping_add(i) as isize) as i32)
            as u8;
        i = i.wrapping_add(1);
    }
    return checksum;
}
unsafe extern "C" fn compat_palette_index(ctx: *const GBContext) -> u8 {
    if !compat_license_is_nintendo(ctx) {
        return 0;
    }
    let checksum = compat_title_checksum(ctx);
    for i in 0..94 {
        if compat_title_checksums[i] != checksum {
            continue;
        }
        if i >= compat_first_duplicate_index {
            let fourth = if !ctx.is_null() && !(*ctx).rom.is_null() && (*ctx).rom_size > 0x137 {
                *(*ctx).rom.add(0x137)
            } else {
                0
            };
            if fourth as core::ffi::c_char
                != compat_dup_fourth_letters[i - compat_first_duplicate_index]
            {
                continue;
            }
        }
        return compat_palette_per_checksum[i];
    }
    0
}
unsafe extern "C" fn compat_copy_palette_bytes(dst: *mut u8, word_offset: u8) {
    let mut i: usize = 0;
    while i < 4 {
        let palette_rgb555: u16 = compat_palette_words[usize::from(word_offset) + i];
        *dst.offset(i.wrapping_mul(2) as isize) = (palette_rgb555 as i32 & 0xff) as u8;
        *dst.offset(i.wrapping_mul(2).wrapping_add(1) as isize) =
            (palette_rgb555 as i32 >> 8) as u8;
        i = i.wrapping_add(1);
    }
}
unsafe extern "C" fn ppu_fill_palette_ram(palette_ram: *mut u8, color: u16) {
    let mut palette: usize = 0;
    while palette < 8 {
        let mut entry: usize = 0;
        while entry < 4 {
            let index: usize = palette.wrapping_mul(8).wrapping_add(entry.wrapping_mul(2));
            *palette_ram.offset(index as isize) = (color as i32 & 0xff) as u8;
            *palette_ram.offset(index.wrapping_add(1) as isize) = (color as i32 >> 8) as u8;
            entry = entry.wrapping_add(1);
        }
        palette = palette.wrapping_add(1);
    }
}
unsafe extern "C" fn ppu_load_compatibility_palettes(ppu: *mut GBPPU, ctx: *const GBContext) {
    let palette_index: u8 = (compat_palette_index(ctx) as i32 & 0x7f) as u8;
    let combo_index: usize = (palette_index as usize).wrapping_mul(3);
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
    compat_copy_palette_bytes(
        (&raw mut (*ppu).obj_palette_ram as *mut u8).add(0) as *mut u8,
        compat_palette_combo_offsets[combo_index.wrapping_add(0) as usize],
    );
    compat_copy_palette_bytes(
        (&raw mut (*ppu).obj_palette_ram as *mut u8).add(8) as *mut u8,
        compat_palette_combo_offsets[combo_index.wrapping_add(1) as usize],
    );
    compat_copy_palette_bytes(
        (&raw mut (*ppu).bg_palette_ram as *mut u8).add(0) as *mut u8,
        compat_palette_combo_offsets[combo_index.wrapping_add(2) as usize],
    );
}
