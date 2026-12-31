// The reference scanline path uses latched registers. The live dot renderer
// below samples changing registers as pixels leave the transfer pipeline.
const WIDTH: usize = 160;
const OAM_LIMIT: usize = 10;

fn window_visible(p: &GBPPU, color: bool) -> bool {
    p.latched_lcdc & 0x20 != 0
        && p.latched_wx <= 166
        && p.latched_wy <= p.ly
        && (color || p.latched_lcdc & 1 != 0)
}

fn tile_pixel(lo: u8, hi: u8, bit: u8) -> u8 {
    ((lo >> bit) & 1) | (((hi >> bit) & 1) << 1)
}

struct ScanlineSource {
    lcdc: u8,
    window_origin: i32,
    window_line: u8,
    scroll_x: u8,
    background_y: u8,
}

impl ScanlineSource {
    fn coordinates(&self, x: usize, in_window: bool) -> (u16, u8, u8) {
        if in_window {
            (
                get_window_tilemap_addr(self.lcdc),
                (x as i32 - self.window_origin) as u8,
                self.window_line,
            )
        } else {
            (
                get_bg_tilemap_addr(self.lcdc),
                (x as u8).wrapping_add(self.scroll_x),
                self.background_y,
            )
        }
    }
}

// The sprite pass needs the original colour and tile priority before palette mapping.
struct BackgroundLine {
    raw: [u8; WIDTH],
    priority: [bool; WIDTH],
}

fn render_bg_scanline(p: &mut GBPPU, vram: &[u8], color: bool, background: &mut BackgroundLine) {
    let lcdc = p.latched_lcdc;
    let window = window_visible(p, color);
    let start = usize::from(p.ly) * WIDTH;
    #[cfg(raster)]
    let pixels = p.framebuffer.get_mut();
    #[cfg(not(raster))]
    let pixels = &mut p.framebuffer;
    let Some(row) = pixels.get_mut(start..start + WIDTH) else {
        return;
    };
    if lcdc & 0x80 == 0 || (!color && lcdc & 1 == 0) {
        row.fill(0);
        return;
    }
    // WX is seven dots ahead of the first window pixel. With WX below 7
    // the left part of the tile has already scrolled off the display.
    let origin = i32::from(p.latched_wx) - 7;
    let source = ScanlineSource {
        lcdc,
        window_origin: origin,
        window_line: p.window_line,
        scroll_x: p.latched_scx,
        background_y: p.ly.wrapping_add(p.latched_scy),
    };
    let mut x = 0;
    while x < WIDTH {
        let in_window = window && x as i32 >= origin;
        let (map, sx, sy) = source.coordinates(x, in_window);
        let (lo, hi, attr) = scanline_tile(vram, map, lcdc, (sx, sy), color);
        let mut end = (x + 8 - usize::from(sx % 8)).min(WIDTH);
        if window && !in_window {
            end = end.min(origin as usize);
        }
        for screen in x..end {
            let col = sx % 8 + (screen - x) as u8;
            let pixel = tile_pixel(lo, hi, if attr & 0x20 != 0 { col } else { 7 - col });
            background.raw[screen] = pixel;
            background.priority[screen] = attr & 0x80 != 0;
            row[screen] = if color {
                pixel
            } else {
                apply_palette(pixel, p.latched_bgp)
            };
        }
        x = end;
    }
    if window {
        p.window_triggered = true;
        p.window_line = p.window_line.wrapping_add(1);
    }
}

fn scanline_tile(vram: &[u8], map: u16, lcdc: u8, (sx, sy): (u8, u8), color: bool) -> (u8, u8, u8) {
    let tile = usize::from(map - 0x8000) + usize::from(sy / 8) * 32 + usize::from(sx / 8);
    let attr = if color {
        vram.get(tile + 0x2000).copied().unwrap_or(0xff)
    } else {
        0
    };
    let bank = usize::from(attr & 8 != 0) * 0x2000;
    let index = vram.get(tile).copied().unwrap_or(0xff);
    let line = if attr & 0x40 != 0 { 7 - sy % 8 } else { sy % 8 };
    let base =
        bank + usize::from(get_tile_data_addr(lcdc, index, false) - 0x8000) + usize::from(line) * 2;
    let lo = vram.get(base).copied().unwrap_or(0xff);
    let hi = vram.get(base + 1).copied().unwrap_or(0xff);
    (lo, hi, attr)
}
