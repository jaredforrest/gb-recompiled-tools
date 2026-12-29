#[inline(always)]
unsafe fn bus_read_blocked(ctx: *mut GBContext, addr: u16) -> u8 {
    let address = i32::from(addr);
    if !gb_is_cgb_hardware(ctx)
        && (*ctx).dma.active != 0
        && (*ctx).dma.progress as i32 > 0
        && address < 0xfe00
    {
        let source_addr: u16 = (((*ctx).dma.active_source_high as u16 as i32) << 8
            | ((*ctx).dma.progress as u32).wrapping_sub(1) as u16 as i32)
            as u16;
        return gb_direct_read_oam_dma_source(ctx, source_addr);
    }
    return 0xff;
}

#[inline(always)]
unsafe fn bus_read_mapped(ctx: *mut GBContext, addr: u16, trigger_oam_bug: bool) -> u8 {
    let address = i32::from(addr);
    if address < 0x8000 {
        let mut rom_offset: size_t = 0;
        return (if gb_resolve_rom_offset(ctx, addr, &raw mut rom_offset) as i32 != 0 {
            gbrt_data_mod_read_rom(ctx, rom_offset, false) as i32
        } else {
            0xff
        }) as u8;
    }
    if address < 0xa000 {
        gb_sync(ctx);
        if gb_ppu_blocks_cpu_vram_read(ctx) {
            return 0xff;
        }
        return *(*ctx)
            .vram
            .offset(((*ctx).vram_bank as i32 * 0x2000 + (address - 0x8000)) as isize);
    }
    if address < 0xc000 {
        return bus_read_eram(ctx, addr);
    }
    if address < 0xd000 {
        return *(*ctx).wram.offset((address - 0xc000) as isize);
    }
    if address < 0xe000 {
        return *(*ctx)
            .wram
            .offset(((*ctx).wram_bank as i32 * 0x1000 + (address - 0xd000)) as isize);
    }
    if address < 0xfe00 {
        return gbrt_read8_impl(ctx, (address - 0x2000) as u16, trigger_oam_bug);
    }
    if address < 0xff00 {
        return bus_read_oam(ctx, addr, trigger_oam_bug);
    }
    if address < 0xff80 {
        return bus_read_io(ctx, addr);
    }
    if address < 0xffff {
        return *(*ctx).hram.offset((address - 0xff80) as isize);
    }
    if address == 0xffff {
        return *(*ctx).io.add(0x80);
    }
    return 0xff;
}

#[inline(always)]
unsafe fn bus_read_eram(ctx: *mut GBContext, addr: u16) -> u8 {
    let address = i32::from(addr);
    if (*ctx).ram_enabled == 0 {
        return 0xff;
    }
    if (*ctx).rtc_mode != 0 {
        match (*ctx).rtc_reg as i32 {
            8 => return (*ctx).rtc.latched_s,
            9 => return (*ctx).rtc.latched_m,
            10 => return (*ctx).rtc.latched_h,
            11 => return (*ctx).rtc.latched_dl,
            12 => return (*ctx).rtc.latched_dh,
            _ => return 0xff,
        }
    }
    if (*ctx).mbc_type as i32 >= 0x5 && (*ctx).mbc_type as i32 <= 0x6 {
        if !(*ctx).eram.is_null() {
            return (*(*ctx).eram.offset((address - 0xa000 & 0x1ff) as isize) as i32 | 0xf0) as u8;
        }
        return 0xff;
    }
    if !(*ctx).eram.is_null() && (*ctx).eram_size != 0 {
        return *(*ctx).eram.offset(gb_eram_index(ctx, addr) as isize);
    }
    return 0xff;
}

#[inline(always)]
unsafe fn bus_read_oam(ctx: *mut GBContext, addr: u16, trigger_oam_bug: bool) -> u8 {
    let address = i32::from(addr);
    gb_sync(ctx);
    if trigger_oam_bug {
        gbrt_trigger_oam_bug_read(ctx, addr);
    }
    if address >= 0xfea0 {
        return 0xff;
    }
    if gb_ppu_blocks_cpu_oam_read(ctx) {
        return 0xff;
    }
    return *(*ctx).oam.offset((address - 0xfe00) as isize);
}
