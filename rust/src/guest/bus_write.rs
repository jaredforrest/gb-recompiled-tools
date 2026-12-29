#[inline(always)]
unsafe fn bus_write_mapped(ctx: *mut GBContext, addr: u16, value: u8, trigger_oam_bug: bool) {
    if (addr as i32) < 0x8000 && ((addr as i32) < 0x2000 || addr as i32 >= 0x4000) {
        repeat_stage = 0;
    }
    if (addr as i32) < 0x8000 {
        write_controller(ctx, addr, value);
        return;
    }
    if (addr as i32) < 0xa000 {
        return bus_write_vram(ctx, addr, value);
    }
    if (addr as i32) < 0xc000 {
        return bus_write_eram(ctx, addr, value);
    }
    if (addr as i32) < 0xd000 {
        *(*ctx).wram.offset((i32::from(addr) - 0xc000) as isize) = value;
        return;
    }
    if (addr as i32) < 0xe000 {
        *(*ctx)
            .wram
            .offset(((*ctx).wram_bank as i32 * 0x1000 + (addr as i32 - 0xd000)) as isize) = value;
        return;
    }
    if (addr as i32) < 0xfe00 {
        gbrt_write8_impl(
            ctx,
            (i32::from(addr) - 0x2000) as u16,
            value,
            trigger_oam_bug,
        );
        return;
    }
    if (addr as i32) < 0xff00 {
        return bus_write_oam(ctx, addr, value, trigger_oam_bug);
    }
    if (addr as i32) < 0xff80 {
        return bus_write_io(ctx, addr, value);
    }
    if (addr as i32) < 0xffff {
        *(*ctx).hram.offset((i32::from(addr) - 0xff80) as isize) = value;
        return;
    }
    if addr as i32 == 0xffff {
        *(*ctx).io.add(0x80) = value;
        return;
    }
}

#[inline(always)]
unsafe fn bus_write_vram(ctx: *mut GBContext, addr: u16, value: u8) {
    gb_sync(ctx);
    if *(*ctx).io.add(0x41) as i32 & 3 == 3 {
        gbrt_log_vram_write(
            ctx,
            addr,
            value,
            0,
            b"mode-blocked\0" as *const u8 as *const ::core::ffi::c_char,
        );
        return;
    }
    if *(*ctx).vram.offset((i32::from(addr) - 0x8000) as isize) as i32 != value as i32 {
        video_changed(ctx, (addr as i32 - 0x8000) as u32);
    }
    *(*ctx)
        .vram
        .offset(((*ctx).vram_bank as i32 * 0x2000 + (addr as i32 - 0x8000)) as isize) = value;
    gbrt_log_vram_write(
        ctx,
        addr,
        value,
        1,
        b"cpu\0" as *const u8 as *const ::core::ffi::c_char,
    );
    return;
}

#[inline(always)]
unsafe fn bus_write_eram(ctx: *mut GBContext, addr: u16, value: u8) {
    if (*ctx).ram_enabled == 0 {
        return;
    }
    if (*ctx).rtc_mode != 0 {
        match (*ctx).rtc_reg as i32 {
            8 => {
                (*ctx).rtc.s = (value as i32 % 60) as u8;
            }
            9 => {
                (*ctx).rtc.m = (value as i32 % 60) as u8;
            }
            10 => {
                (*ctx).rtc.h = (value as i32 % 24) as u8;
            }
            11 => {
                (*ctx).rtc.dl = value;
            }
            12 => {
                (*ctx).rtc.dh = value;
                (*ctx).rtc.active = value as i32 & 0x40 == 0;
            }
            _ => {}
        }
        return;
    }
    if (*ctx).mbc_type as i32 >= 0x5 && (*ctx).mbc_type as i32 <= 0x6 {
        if !(*ctx).eram.is_null() {
            *(*ctx).eram.offset((addr as i32 - 0xa000 & 0x1ff) as isize) =
                (i32::from(value) & 0xf) as u8;
        }
        return;
    }
    if !(*ctx).eram.is_null() && (*ctx).eram_size != 0 {
        *(*ctx).eram.offset(gb_eram_index(ctx, addr) as isize) = value;
    }
    return;
}

#[inline(always)]
unsafe fn bus_write_oam(ctx: *mut GBContext, addr: u16, value: u8, trigger_oam_bug: bool) {
    gb_sync(ctx);
    if trigger_oam_bug {
        gbrt_trigger_oam_bug_write(ctx, addr);
    }
    if addr as i32 >= 0xfea0 {
        return;
    }
    if gb_ppu_blocks_cpu_oam_write(ctx) {
        gbrt_log_oam_write(
            ctx,
            addr,
            value,
            0,
            b"mode-blocked\0" as *const u8 as *const ::core::ffi::c_char,
        );
        return;
    }
    super::ppu::invalidate_objects();
    *(*ctx).oam.offset((i32::from(addr) - 0xfe00) as isize) = value;
    gbrt_log_oam_write(
        ctx,
        addr,
        value,
        1,
        b"cpu\0" as *const u8 as *const ::core::ffi::c_char,
    );
    return;
}
