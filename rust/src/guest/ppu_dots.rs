unsafe extern "C" fn ppu_fetch_background_dot(
    ppu: *const GBPPU,
    ctx: *const GBContext,
) -> DotBackgroundPixel {
    let mut pixel: DotBackgroundPixel = DotBackgroundPixel {
        raw_color: 0,
        palette: 0,
        priority: false,
    };
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    let bg_enabled: bool = cgb_mode as i32 != 0 || (*ppu).lcdc as i32 & 0x1 != 0;
    if !bg_enabled {
        return pixel;
    }
    let (tilemap_addr, source_x, source_y) = background_coords(ppu);
    let mut pixel_x: u8 = (source_x & 7) as u8;
    let mut pixel_y: u8 = (source_y & 7) as u8;
    let tile_x: u8 = (source_x >> 3 & 31) as u8;
    let tile_y: u8 = (source_y >> 3 & 31) as u8;
    let map_entry: u16 = (tilemap_addr as u32)
        .wrapping_add((tile_y as u32).wrapping_mul(32))
        .wrapping_add(tile_x as u32) as u16;
    let tile_idx: u8 = vram_read_bank(ctx, 0, map_entry) as u8;
    let mut tile_bank: u8 = 0;
    let mut attr: u8 = 0;
    if cgb_mode {
        attr = vram_read_bank(ctx, 1, map_entry);
        pixel.palette = (attr as i32 & 0x7) as u8;
        tile_bank = (if attr as i32 & 0x8 != 0 { 1 } else { 0 }) as u8;
        pixel.priority = attr as i32 & 0x80 != 0;
        if attr as i32 & 0x20 != 0 {
            pixel_x = (7 - pixel_x as i32) as u8;
        }
        if attr as i32 & 0x40 != 0 {
            pixel_y = (7 - pixel_y as i32) as u8;
        }
    }
    let tile_addr: u16 = get_tile_data_addr((*ppu).lcdc, tile_idx, false) as u16;
    let lo: u8 = vram_read_bank(
        ctx,
        tile_bank,
        (tile_addr as u32).wrapping_add((pixel_y as u32).wrapping_mul(2)) as u16,
    ) as u8;
    let hi: u8 = vram_read_bank(
        ctx,
        tile_bank,
        (tile_addr as u32)
            .wrapping_add((pixel_y as u32).wrapping_mul(2))
            .wrapping_add(1) as u16,
    ) as u8;
    let bit: i32 = 7 - pixel_x as i32;
    pixel.raw_color = ((lo as i32 >> bit) as u32 & 1 | ((hi as i32 >> bit) as u32 & 1) << 1) as u8;
    return pixel;
}

#[inline(always)]
unsafe fn background_coords(ppu: *const GBPPU) -> (u16, i32, i32) {
    let in_window: bool = (*ppu).window_active_line;
    let mut tilemap_addr: u16 = 0;
    let mut source_x: i32 = 0;
    let mut source_y: i32 = 0;
    if in_window {
        source_x = (*ppu).window_pixel_x as i32;
        source_y = (*ppu).window_line as i32;
        tilemap_addr = get_window_tilemap_addr((*ppu).lcdc);
    } else {
        source_x = (*ppu).draw_x as i32 + draw_scroll(&*ppu) as i32 & 0xff;
        source_y = (*ppu).ly as i32 + (*ppu).scy as i32 & 0xff;
        tilemap_addr = get_bg_tilemap_addr((*ppu).lcdc);
    }
    (tilemap_addr, source_x, source_y)
}
unsafe extern "C" fn ppu_fetch_object_dot(
    ppu: *const GBPPU,
    ctx: *const GBContext,
) -> DotObjectPixel {
    let mut chosen: DotObjectPixel = DotObjectPixel {
        present: false,
        raw_color: 0,
        palette: 0,
        behind_bg: false,
    };
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    let dmg_priority: bool = !cgb_mode || (*ppu).opri as i32 != 0;
    let mut chosen_x: i32 = 256;
    let mut chosen_index: i32 = 256;
    if (*ppu).lcdc as i32 & 0x2 == 0 {
        return chosen;
    }
    for slot in 0..(*ppu).visible_sprite_count {
        let oam_entry_slot: i32 = i32::from((*ppu).visible_sprite_indices[slot as usize]);
        let screen_x: i32 = (*ppu).visible_sprite_x[slot as usize] as i32 - 8;
        let sprite_pixel: i32 = (*ppu).draw_x as i32 - screen_x;
        if !(0..8).contains(&sprite_pixel) {
            continue;
        }
        let Some((raw, flags)) =
            object_pixel(ppu, ctx, (slot, oam_entry_slot), sprite_pixel, cgb_mode)
        else {
            continue;
        };
        let mut wins: bool = !chosen.present;
        if !wins && dmg_priority as i32 != 0 {
            wins = screen_x < chosen_x || screen_x == chosen_x && oam_entry_slot < chosen_index;
        } else if !wins {
            wins = oam_entry_slot < chosen_index;
        }
        if wins {
            chosen.present = true;
            chosen.raw_color = raw;
            chosen.palette = if cgb_mode {
                flags & 7
            } else {
                (flags >> 4) & 1
            };
            chosen.behind_bg = flags as i32 & 0x80 != 0;
            chosen_x = screen_x;
            chosen_index = oam_entry_slot;
        }
    }
    return chosen;
}

#[inline(always)]
unsafe fn object_pixel(
    ppu: *const GBPPU,
    ctx: *const GBContext,
    (slot, oam_entry_slot): (u8, i32),
    sprite_pixel: i32,
    cgb_mode: bool,
) -> Option<(u8, u8)> {
    let oam_offset: usize = (oam_entry_slot as usize).wrapping_mul(4);
    let tile_byte: u8 = *(*ctx).oam.offset(oam_offset.wrapping_add(2) as isize);
    let flags: u8 = *(*ctx).oam.offset(oam_offset.wrapping_add(3) as isize);
    let mut line: i32 = (*ppu).ly as i32 - ((*ppu).visible_sprite_y[slot as usize] as i32 - 16);
    let mut tile: u8 = tile_byte;
    let mut bank: u8 = 0;
    if (*ppu).line_sprite_height as i32 == 16 {
        tile = (tile as i32 & 0xfe) as u8;
    }
    if flags as i32 & 0x40 != 0 {
        line = (*ppu).line_sprite_height as i32 - 1 - line;
    }
    if line < 0 || line >= i32::from((*ppu).line_sprite_height) {
        return None;
    }
    if cgb_mode as i32 != 0 && flags as i32 & 0x8 != 0 {
        bank = 1;
    }
    let tile_addr: u16 = 0x8000u32
        .wrapping_add((tile as u32).wrapping_mul(16))
        .wrapping_add((line as u32).wrapping_mul(2)) as u16;
    let lo: u8 = vram_read_bank(ctx, bank, tile_addr) as u8;
    let hi: u8 = vram_read_bank(ctx, bank, (tile_addr as u32).wrapping_add(1) as u16) as u8;
    let bit: i32 = if flags as i32 & 0x20 != 0 {
        sprite_pixel
    } else {
        7 - sprite_pixel
    };
    let raw: u8 = ((lo as i32 >> bit) as u32 & 1 | ((hi as i32 >> bit) as u32 & 1) << 1) as u8;
    (raw != 0).then_some((raw, flags))
}
