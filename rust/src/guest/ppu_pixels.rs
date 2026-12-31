/// Copy only the sampled pixels. A partial transfer can end at any
/// byte, and a queued renderer may own either adjacent interval.
/// The decoded tile is aligned, but the framebuffer need not be.
#[inline(always)]
unsafe fn copy_tile_fragment(mut out: *mut u8, mut src: *const u8, mut n: u32) {
    if n >= 4 && (out.addr() | src.addr()) & 3 == 0 {
        out.cast::<u32>().write(src.cast::<u32>().read());
        if n == 8 {
            out.add(4)
                .cast::<u32>()
                .write(src.add(4).cast::<u32>().read());
            return;
        }
        src = src.add(4);
        out = out.add(4);
        n -= 4;
    }
    for i in 0..n as usize {
        out.add(i).write(src.add(i).read());
    }
}

// Keep the fetch guard in the pixel loop. Even an inline function
// changes Xtensa register allocation here. The snapshot must come
// from the same VRAM generation as a long run.
#[cfg(all(av_commands, raster, parallel_rows))]
macro_rules! queue_short_fetch {
    ($p:ident, $ctx:ident, $count:ident) => {
        (16..48).contains(&$count)
            && !(*$p).window_active_line
            && (*$p).lcdc & 1 != 0
            && $ctx == tracked_video
            && raster::queue_fetch($p, (*$ctx).vram, draw_scroll(&*$p), (*$p).draw_x.into(), $count)
    };
}

#[inline]
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe extern "C" fn dmg_pixels(p: *mut GBPPU, ctx: *const GBContext, mut count: u32) {
    let mut x: u32 = (if (*p).window_active_line as i32 != 0 {
        (*p).window_pixel_x as i32
    } else {
        (*p).draw_x as i32 + draw_scroll(&*p) as i32
    }) as u32;
    let y: u32 = (if (*p).window_active_line as i32 != 0 {
        (*p).window_line as i32
    } else {
        (*p).ly as i32 + (*p).scy as i32
    }) as u32;
    let map: u32 = (((if (*p).window_active_line as i32 != 0 {
        get_window_tilemap_addr((*p).lcdc) as i32
    } else {
        get_bg_tilemap_addr((*p).lcdc) as i32
    }) - 0x8000) as u32)
        .wrapping_add((y & 248) << 2);
    let mut dest: u32 = ((*p).ly as u32)
        .wrapping_mul(160)
        .wrapping_add((*p).draw_x as u32);
    if flat_pixels(
        (&raw mut (*p).framebuffer).cast::<u8>().add(dest as usize),
        (*p).bgp,
        count,
    ) {
        return;
    }
    #[cfg(all(av_commands, raster, parallel_rows))]
    if queue_short_fetch!(p, ctx, count) {
        return;
    }
    #[cfg(all(raster, clip_jobs))]
    if (16..48).contains(&count) && (*p).lcdc & 1 != 0
        && raster::queue_clip(p, (*ctx).vram, map, x, y, count)
    {
        return;
    }
    if count >= 48 && !(*p).window_active_line && (*p).lcdc as i32 & 0x1 != 0 {
        return blit_long_run(p, ctx, y, count);
    }
    while count != 0 {
        let mut lo: u32 = 0;
        let mut hi: u32 = 0;
        if (*p).lcdc as i32 & 0x1 != 0 {
            let tile: u8 = *(*ctx).vram.offset(map.wrapping_add(x >> 3 & 31) as isize);
            let addr: u32 = ((get_tile_data_addr((*p).lcdc, tile, false) as i32 - 0x8000) as u32)
                .wrapping_add(2u32.wrapping_mul(y & 7));
            lo = *(*ctx).vram.offset(addr as isize) as u32;
            hi = *(*ctx).vram.offset(addr.wrapping_add(1) as isize) as u32;
        }
        let first = x & 7;
        let n = count.min(8 - first);
        let out = (&raw mut (*p).framebuffer).cast::<u8>().add(dest as usize);
        draw_fragment(p, out, lo, hi, first, n);
        dest = dest.wrapping_add(n);
        x = x.wrapping_add(n);
        count = count.wrapping_sub(n);
    }
}

#[inline(always)]
unsafe fn blit_long_run(p: *mut GBPPU, ctx: *const GBContext, y: u32, count: u32) {
    // The caller clips at each window or sprite edge. An overlapping
    // object is at most eight pixels wide. A run this long has no
    // object overlay and no flat palette (handled above). Capture
    // tile bytes now, and only paint the exact half-open interval.
    let scroll = draw_scroll(&*p);
    let left = u32::from((*p).draw_x);
    #[cfg(all(raster, parallel_rows))]
    if ctx == tracked_video && raster::queue_fetch(p, (*ctx).vram, scroll, left, count) {
        return;
    }
    #[cfg(raster)]
    if let Some((key, slot)) = raster::span_key((*p).ly) {
        (*key).bgp = (*p).bgp;
        (*key).scx = scroll;
        source_words(
            (&raw mut (*key).data).cast(),
            (*ctx).vram,
            (*p).lcdc,
            get_bg_tilemap_addr((*p).lcdc) as u32,
            u32::from(scroll),
            y,
            160,
            u32::from((*p).ly),
        );
        raster::enqueue(Surface::live(p), left, left + count, true, slot);
        return;
    }
    let mut words: [u16; 21] = [0; 21];
    source_words(
        &raw mut words as *mut u16,
        (*ctx).vram,
        (*p).lcdc,
        get_bg_tilemap_addr((*p).lcdc) as u32,
        u32::from(scroll),
        y,
        160,
        (*p).ly as u32,
    );
    #[cfg(raster)]
    raster::finish();
    blit_tiles(
        Surface::live(p),
        &raw mut words as *mut u16,
        ((*p).ly as i32 * 160) as u32,
        u32::from(scroll & 7),
        160,
        left,
        left + count,
    );
}

#[inline(always)]
unsafe fn draw_fragment(p: *const GBPPU, out: *mut u8, lo: u32, hi: u32, first: u32, n: u32) {
    if cfg!(clip_jobs) && n == 1 {
        // The requested dot needs only two bits. Do not populate an
        // entire decoded tile just to use one pixel at a transfer edge.
        let color = tile_pixel(lo as u8, hi as u8, 7 - first as u8);
        out.write(apply_palette(color, (*p).bgp));
    } else if cfg!(clip_jobs) && (lo | hi) == 0 {
        // Raw color zero can map to any of the four DMG shades.
        core::ptr::write_bytes(out, (*p).bgp & 3, n as usize);
    } else {
        let row = dmg_decode(p, lo, hi);
        let src = (&raw const (*row).shades).cast::<u8>().add(first as usize);
        copy_tile_fragment(out, src, n);
    }
}
