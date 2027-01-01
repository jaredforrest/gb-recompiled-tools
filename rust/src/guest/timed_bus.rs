// The bus transaction happens before the final tick. Moving it across
// that tick changes visible DIV, TIMA and LCD register values.

#[inline(never)]
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe extern "C" fn gbrt_timed_bus_read8(
    ctx: *mut GBContext,
    addr: u16,
    leading_cycles: u8,
) -> u8 {
    let ram = super::gbrt::reserve_ram(ctx, addr, leading_cycles);
    if !ram.is_null() {
        return *ram;
    }
    // STAT and LY sample at different points of the read machine cycle.
    if matches!(addr, 0xff41 | 0xff44) && leading_cycles >= 3 && (*ctx).config.model == GB_MODEL_DMG
    {
        let n = if addr == 0xff44 { 2 } else { 3 };
        gb_tick(ctx, u32::from(leading_cycles - n));
        let value = gb_read8(ctx, addr);
        gb_tick(ctx, u32::from(n) + 1);
        return value;
    }
    gb_tick(ctx, u32::from(leading_cycles));
    let value = gb_read8(ctx, addr);
    gb_tick(ctx, 1);
    value
}
#[inline(never)]
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe extern "C" fn gbrt_timed_bus_write8(
    ctx: *mut GBContext,
    addr: u16,
    value: u8,
    leading_cycles: u8,
) {
    let ram = super::gbrt::reserve_ram(ctx, addr, leading_cycles);
    if !ram.is_null() {
        *ram = value;
        return;
    }
    if matches!(addr, 0xff40 | 0xff43 | 0xff47..=0xff49) && (*ctx).config.model == GB_MODEL_DMG {
        return dmg_lcd_write(ctx, addr, value, leading_cycles);
    }
    gb_tick(ctx, u32::from(leading_cycles));
    gb_write8(ctx, addr, value);
    gb_tick(ctx, 1);
}

// Keep the LCD strobe sequence out of each generated store site.
#[inline(never)]
unsafe fn dmg_lcd_write(ctx: *mut GBContext, addr: u16, value: u8, leading_cycles: u8) {
    // DMG LCD writes become visible within the last machine cycle.
    // Keep the instruction length fixed, including the one-dot palette
    // conflict where the LCD sees the bitwise OR of both values.
    {
        let enabling = addr == 0xff40
            && value & 128 != 0
            && !(*ctx).ppu.is_null()
            && (*(*ctx).ppu.cast::<GBPPU>()).lcdc & 128 == 0;
        let advance = if enabling { 4 } else { 3 };
        if (enabling || addr != 0xff40) && leading_cycles >= advance {
            gb_tick(ctx, u32::from(leading_cycles - advance));
            let palette = addr >= 0xff47;
            if palette {
                let old = gb_read8(ctx, addr);
                gb_write8(ctx, addr, old | value);
                gb_tick(ctx, 1);
            }
            gb_write8(ctx, addr, value);
            gb_tick(ctx, u32::from(advance) + 1 - u32::from(palette));
            return;
        }
    }
    gb_tick(ctx, u32::from(leading_cycles));
    gb_write8(ctx, addr, value);
    gb_tick(ctx, 1);
}
