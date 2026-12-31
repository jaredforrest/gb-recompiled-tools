fn render_sprites_scanline(
    p: &mut GBPPU,
    vram: &[u8],
    oam: &[u8],
    color: bool,
    background: &BackgroundLine,
) {
    if p.latched_lcdc & 2 == 0 {
        return;
    }
    let (mut sprites, count) = select_sprites(p, vram, oam, color);
    if !color || p.opri != 0 {
        sort_scanline(&mut sprites[..count]);
    }
    let mut claimed = [false; WIDTH];
    for sprite in sprites.iter().take(count) {
        for col in 0..8 {
            let x = (sprite.screen_x + col) as usize;
            if x >= WIDTH || claimed[x] {
                continue;
            }
            let bit = if sprite.flags & 0x20 != 0 {
                col
            } else {
                7 - col
            };
            let pixel = tile_pixel(sprite.lo, sprite.hi, bit as u8);
            if pixel == 0 {
                continue;
            }
            // A hidden opaque sprite still masks lower priority sprites.
            claimed[x] = true;
            if background.raw[x] != 0
                && (!color || p.latched_lcdc & 1 != 0)
                && (background.priority[x] || sprite.behind_bg)
            {
                continue;
            }
            let palette = [p.latched_obp0, p.latched_obp1][usize::from(sprite.palette != 0)];
            #[cfg(raster)]
            let pixels = p.framebuffer.get_mut();
            #[cfg(not(raster))]
            let pixels = &mut p.framebuffer;
            pixels[usize::from(p.ly) * WIDTH + x] = if color {
                pixel
            } else {
                apply_palette(pixel, palette)
            };
        }
    }
}
fn select_sprites(
    p: &GBPPU,
    vram: &[u8],
    oam: &[u8],
    color: bool,
) -> ([ScanlineSprite; OAM_LIMIT], usize) {
    let height = if p.latched_lcdc & 4 != 0 { 16 } else { 8 };
    let mut sprites = [ScanlineSprite::default(); OAM_LIMIT];
    let mut count = 0;
    // Select in OAM order before applying horizontal priority. Offscreen
    // sprites still use one of the ten slots.
    for (index, entry) in oam.chunks_exact(4).enumerate() {
        let [y, x, tile, flags] = [entry[0], entry[1], entry[2], entry[3]];
        let mut line = i32::from(p.ly) + 16 - i32::from(y);
        if !(0..height).contains(&line) {
            continue;
        }
        if flags & 0x40 != 0 {
            line = height - 1 - line;
        }
        let tile = if height == 16 { tile & 0xfe } else { tile };
        let bank = usize::from(color && flags & 8 != 0) * 0x2000;
        let base = bank + usize::from(tile) * 16 + line as usize * 2;
        sprites[count] = ScanlineSprite {
            oam_index: index as i32,
            screen_x: i32::from(x) - 8,
            x_pos: x,
            flags,
            palette: if color { flags & 7 } else { (flags >> 4) & 1 },
            behind_bg: flags & 0x80 != 0,
            lo: vram.get(base).copied().unwrap_or(0xff),
            hi: vram.get(base + 1).copied().unwrap_or(0xff),
        };
        count += 1;
        if count == OAM_LIMIT {
            break;
        }
    }
    (sprites, count)
} // At most ten objects. Stable insertion keeps equal X in OAM order.
fn sort_scanline(sprites: &mut [ScanlineSprite]) {
    let count = sprites.len();
    for end in 1..count {
        let mut i = end;
        while i > 0 && sprites[i - 1].x_pos > sprites[i].x_pos {
            sprites.swap(i - 1, i);
            i -= 1;
        }
    }
}
