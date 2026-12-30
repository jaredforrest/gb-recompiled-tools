// DMG LCD status is a bus signal. Keep its phase separate from interrupt
// generation and VRAM/OAM access restrictions. The core counts dots from
// the scanline scheduler boundary, not from the LY transition.
fn dmg_lcd_read(p: &GBPPU, addr: u16) -> u8 {
    use super::ppu::{LCD_STARTUP_HBLANK, LCD_STARTUP_NONE};
    if p.lcdc & 0x80 == 0 {
        return if addr == 0xff44 { p.ly } else { p.stat | 0x80 };
    }
    let startup = u32::from(p.lcd_startup_phase);
    let horizontal = p.mode == PPU_MODE_HBLANK
        && p.scanline < 143
        && matches!(startup, LCD_STARTUP_NONE | LCD_STARTUP_HBLANK);
    let left = u32::from(p.hblank_length).saturating_sub(p.mode_cycles);
    if addr == 0xff44 {
        // The abbreviated first line lacks the normal early OAM interrupt.
        let lead = if startup == LCD_STARTUP_NONE { 3 } else { 2 };
        return if horizontal && left <= lead {
            p.scanline + 1
        } else {
            p.ly
        };
    }
    let mode = dmg_lcd_mode(p, horizontal, left, startup);
    let coincidence = if p.mode == PPU_MODE_OAM && p.scanline == p.lyc {
        4
    } else if horizontal && left <= 3 {
        0
    } else {
        p.stat & 4
    };
    (p.stat & !7) | coincidence | mode | 128
}
// LY advances before mode 2. The transition to mode 3 follows 80
// dots later. At the right edge allow for an outstanding object stall.
fn dmg_lcd_mode(p: &GBPPU, horizontal: bool, left: u32, startup: u32) -> u8 {
    use super::ppu::LCD_STARTUP_MODE0;
    let mode = match p.mode {
        PPU_MODE_HBLANK if startup == LCD_STARTUP_MODE0 => {
            if p.mode_cycles >= 80 {
                3
            } else {
                0
            }
        }
        PPU_MODE_HBLANK if horizontal && left <= 2 => 2,
        PPU_MODE_HBLANK => 0,
        PPU_MODE_OAM if p.mode_cycles >= 78 => 3,
        PPU_MODE_OAM => 2,
        PPU_MODE_DRAW => {
            let lead = if p.visible_sprite_count > 0 { 3 } else { 2 };
            let remaining = 160u16.saturating_sub(p.draw_x) + u16::from(p.draw_stall);
            if remaining <= lead {
                0
            } else {
                3
            }
        }
        _ => p.visible_mode,
    };
    mode
}

// Called at the actual timed bus strobe. Only HBlank dots precede it.
// LY changes up to three dots before mode 2. No scroll value is sampled
// by the LCD or DMA in the proven interval. Keep the trailing CPU ticks.
#[cfg(all(blank_bus, not(ppu_window)))]
#[inline(always)]
unsafe fn inside_blank(c: *mut GBContext) -> bool {
    if !reserved_io(c) { return false; }
    let p = (*c).ppu.cast::<GBPPU>();
    let elapsed = s3_cpu.span.wrapping_sub((*c).safe_ticks);
    (*p).mode == PPU_MODE_HBLANK && (*p).lcdc & 128 != 0
        && (*p).lcd_startup_phase == 0 && (*p).scanline == (*p).ly
        && elapsed.saturating_add((*p).mode_cycles).saturating_add(3) < u32::from((*p).hblank_length)
}
