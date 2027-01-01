#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe fn source_words(
    dst: *mut u16,
    v: *const u8,
    lcdc: u8,
    (mut map, x, y): (u32, u32, u32),
    (pixels, line): (u32, u32),
) -> u32 {
    if pixels == 0 {
        return 0;
    }
    let n: u32 = if pixels == 160 {
        21
    } else {
        (x & 7).wrapping_add(pixels).wrapping_add(7) >> 3
    };
    map = map.wrapping_sub(0x8000).wrapping_add((y & 248) << 2);
    if n == 21
        && !band_owner.is_null()
        && band_owner == v
        && line < 144
        && v.cast::<u16>().is_aligned()
    {
        refresh_band(v, lcdc, map, x, line); // VRAM tiles start at multiples of 16. Each row is two
                                             // consecutive bitplanes, so one aligned load preserves both.
                                             // Unaligned guest buffers use the byte path below.
        let row = (y & 7) as usize;
        for i in 0..21 {
            let planes = tile_band.tile[i].cast::<u16>().add(row).read();
            dst.add(i).write(u16::from_le(planes));
        }
        return n;
    }
    subscribe(384u32.wrapping_add(map.wrapping_sub(6144) >> 5), line);
    let mut base: u32 = 2u32.wrapping_mul(y & 7);
    let flip: u32 = (if lcdc as i32 & 0x10 != 0 { 0 } else { 128 }) as u32;
    base = base.wrapping_add(flip.wrapping_mul(16));
    let mut i_1: u32 = 0;
    while i_1 < n {
        let t: u32 =
            *v.offset(map.wrapping_add((x >> 3).wrapping_add(i_1) & 31) as isize) as u32 ^ flip;
        subscribe((base >> 4).wrapping_add(t), line);
        let bits_0: *const u8 = v
            .offset(base as isize)
            .offset(16u32.wrapping_mul(t) as isize);
        *dst.offset(i_1 as isize) = (*bits_0.add(0) as i32 | (*bits_0.add(1) as i32) << 8) as u16;
        i_1 = i_1.wrapping_add(1);
    }
    return n;
}

#[inline(always)]
unsafe fn refresh_band(v: *const u8, lcdc: u8, map: u32, x: u32, line: u32) {
    let column: u32 = x >> 3 & 31;
    let tile_mode: u32 = (lcdc as i32 & 0x10 != 0) as i32 as u32;
    let key: u32 = map << 11 | tile_mode << 10 | (line >> 3) << 5 | column;
    if tile_band.vram != v || tile_band.key != key {
        let word: u32 = line >> 5;
        let mask: u32 = (255) << (line & 24);
        subscribers[384u32.wrapping_add(map.wrapping_sub(6144) >> 5) as usize][word as usize] =
            (subscribers[384u32.wrapping_add(map.wrapping_sub(6144) >> 5) as usize][word as usize]
                as u32
                | mask) as u32;
        let mut i: u32 = 0;
        while i < 21 {
            let mut id: u32 =
                *v.offset(map.wrapping_add(column.wrapping_add(i) & 31) as isize) as u32;
            if tile_mode == 0 && id < 128 {
                id = id.wrapping_add(256);
            }
            subscribers[id as usize][word as usize] =
                (subscribers[id as usize][word as usize] as u32 | mask) as u32;
            tile_band.tile[i as usize] = v.offset(16u32.wrapping_mul(id) as isize);
            i = i.wrapping_add(1);
        }
        tile_band.key = key;
        tile_band.vram = v;
    }
}
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe extern "C" fn describe_line(key: *mut LineKey, p: *const GBPPU, c: *const GBContext) {
    *key = LineKey {
        lcdc: (*p).lcdc,
        scx: (*p).scx,
        wx: (*p).wx,
        wy_trigger: (*p).window_y_triggered as u8,
        bgp: (*p).bgp,
        obp0: (*p).obp0,
        obp1: (*p).obp1,
        count: (*p).visible_sprite_count,
        data: [0; 22],
        obj: [[0; 4]; 10],
    };
    if (*p).lcdc as i32 & 0x1 != 0 {
        let mut cut: u32 = 160;
        if (*p).lcdc as i32 & 0x20 != 0
            && (*p).window_y_triggered as i32 != 0
            && (*p).wx as i32 <= 166
        {
            cut = (if ((*p).wx as i32) < 7 {
                0
            } else {
                (*p).wx as i32 - 7
            }) as u32;
        }
        let n: u32 = source_words(
            &raw mut (*key).data as *mut u16,
            (*c).vram,
            (*p).lcdc,
            (
                get_bg_tilemap_addr((*p).lcdc) as u32,
                (*p).scx as u32,
                ((*p).ly as i32 + (*p).scy as i32) as u32,
            ),
            (cut, (*p).ly as u32),
        );
        if cut < 160 {
            source_words(
                (&raw mut (*key).data as *mut u16).offset(n as isize),
                (*c).vram,
                (*p).lcdc,
                (
                    get_window_tilemap_addr((*p).lcdc) as u32,
                    (if ((*p).wx as i32) < 7 {
                        7 - (*p).wx as i32
                    } else {
                        0
                    }) as u32,
                    (*p).window_line as u32,
                ),
                (160u32.wrapping_sub(cut), (*p).ly as u32),
            );
        }
    }
}
unsafe extern "C" fn describe_objects(key: *mut LineKey, p: *const GBPPU, c: *const GBContext) {
    let mut i: u32 = 0;
    while i < (*p).visible_sprite_count as u32 {
        #[rustfmt::skip]
        let off = (4
            * (*p).visible_sprite_indices[i as usize] as i32) as u32;
        let mut tile: u32 = *(*c).oam.offset(off.wrapping_add(2) as isize) as u32;
        let flags: u32 = *(*c).oam.offset(off.wrapping_add(3) as isize) as u32;
        let mut line: u32 = ((*p).ly as i32 + 16 - (*p).visible_sprite_y[i as usize] as i32) as u32;
        if (*p).line_sprite_height as i32 == 16 {
            tile &= 254;
        }
        if flags & 0x40 != 0 {
            line = (((*p).line_sprite_height as i32 - 1) as u32).wrapping_sub(line);
        }
        let addr: u32 = 16u32
            .wrapping_mul(tile)
            .wrapping_add(2u32.wrapping_mul(line));
        (*key).obj[i as usize][0] = (*p).visible_sprite_x[i as usize];
        (*key).obj[i as usize][1] = flags as u8;
        (*key).obj[i as usize][2] = *(*c).vram.offset(addr as isize);
        (*key).obj[i as usize][3] = *(*c).vram.offset(addr.wrapping_add(1) as isize);
        i = i.wrapping_add(1);
    }
}
