const ROM_BANK_BYTES: usize = 0x4000;

unsafe fn gb_wrap_rom_bank(ctx: *const GBContext, bank: u32) -> u16 {
    if ctx.is_null() || (*ctx).rom_size < ROM_BANK_BYTES {
        return 0;
    }
    let count = ((*ctx).rom_size / ROM_BANK_BYTES) as u32;
    if count == 0 {
        0
    } else {
        (bank % count) as u16
    }
}

#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_resolve_rom_bank(ctx: *const GBContext, addr: u16) -> u16 {
    if ctx.is_null() || addr >= 0x8000 {
        return 0;
    }
    let controller = i32::from((*ctx).mbc_type);
    // Existing 1 MiB MBC3 shortcut. Bank zero remaps before mirroring.
    if controller == 0x13 && (*ctx).rom_size == 1 << 20 {
        let bank = u32::from((*ctx).rom_bank_low) & 127;
        return if addr < 0x4000 {
            0
        } else if bank != 0 {
            (bank & 63) as u16
        } else {
            1
        };
    }
    if (1..=3).contains(&controller) {
        return mbc1_bank(ctx, addr);
    }
    if (addr as i32) < 0x4000 {
        return 0;
    }
    // MBC2 and MBC3 remap switchable bank zero. MBC5 allows it.

    let low = u32::from((*ctx).rom_bank_low);
    let bank = match controller {
        5..=6 => (low & 15).max(1),
        0xf..=0x13 => (low & 127).max(1),
        0x19..=0x1e => u32::from((*ctx).rom_bank_upper & 1) << 8 | low,
        0 | 8 | 9 => 1,
        _ => u32::from((*ctx).rom_bank),
    };
    gb_wrap_rom_bank(ctx, bank)
}

#[inline(always)]
unsafe fn mbc1_bank(ctx: *const GBContext, addr: u16) -> u16 {
    // MBC1M still tests all five low bits for bank zero before masking.
    let raw_low = (*ctx).rom_bank_low & 31;
    let shift = if (*ctx).mbc1_multicart != 0 { 4 } else { 5 };
    let high: u16 = ((i32::from((*ctx).rom_bank_upper) & 3) << shift) as u16;
    if (addr as i32) < 0x4000 {
        return gb_wrap_rom_bank(
            ctx,
            if (*ctx).mbc_mode != 0 {
                u32::from(high)
            } else {
                0
            },
        );
    }
    let mut low = if (*ctx).mbc1_multicart != 0 {
        u16::from(raw_low & 15)
    } else {
        u16::from(raw_low)
    };
    if raw_low == 0 {
        low = 1;
    }
    return gb_wrap_rom_bank(ctx, u32::from(high | low));
}
unsafe fn gb_resolve_rom_offset(ctx: *const GBContext, addr: u16, out_offset: *mut usize) -> bool {
    if ctx.is_null() || out_offset.is_null() || addr >= 0x8000 {
        return false;
    }
    let bank = usize::from(gb_resolve_rom_bank(ctx, addr));
    let offset = bank * ROM_BANK_BYTES + usize::from(addr & 0x3fff);
    if offset >= (*ctx).rom_size {
        return false;
    }
    *out_offset = offset;
    true
}
// Keep the controller writes inline with the CPU bus.
#[inline(always)]
unsafe fn write_controller(ctx: *mut GBContext, addr: u16, value: u8) {
    let controller = i32::from((*ctx).mbc_type);

    match controller {
        1..=3 => write_mbc1(ctx, addr, value),
        5..=6 => write_mbc2(ctx, addr, value),
        0xf..=0x13 => write_mbc3(ctx, addr, value),
        0x19..=0x1e => write_mbc5(ctx, addr, value),
        _ if (0x2000..0x4000).contains(&addr) => {
            (*ctx).rom_bank_low = (i32::from(value) & 0x1f) as u8;
            (*ctx).rom_bank = (value as i32 & 0x1f) as u16;
            if (*ctx).rom_bank == 0 {
                (*ctx).rom_bank = 1;
            }
        }
        _ => {}
    }
}
#[inline(always)]
unsafe fn write_mbc1(ctx: *mut GBContext, addr: u16, value: u8) {
    if i32::from(addr) < 0x2000 {
        (*ctx).ram_enabled = u8::from(i32::from(value) & 0xf == 0xa);
    } else if i32::from(addr) < 0x4000 {
        (*ctx).rom_bank_low = (i32::from(value) & 0x1f) as u8;
    } else if i32::from(addr) < 0x6000 {
        (*ctx).rom_bank_upper = (i32::from(value) & 0x3) as u8;
        if (*ctx).mbc_mode != 0 {
            (*ctx).ram_bank = (*ctx).rom_bank_upper;
        }
    } else {
        (*ctx).mbc_mode = (i32::from(value) & 0x1) as u8;
        if (*ctx).mbc_mode == 0 {
            (*ctx).ram_bank = 0;
        } else {
            (*ctx).ram_bank = (*ctx).rom_bank_upper;
        }
    }
    (*ctx).rom_bank = gb_resolve_rom_bank(ctx, 0x4000);
}

#[inline(always)]
unsafe fn write_mbc2(ctx: *mut GBContext, addr: u16, value: u8) {
    if i32::from(addr) < 0x4000 {
        if addr as i32 & 0x100 != 0 {
            (*ctx).rom_bank_low = (i32::from(value) & 0xf) as u8;
            (*ctx).rom_bank = gb_resolve_rom_bank(ctx, 0x4000);
        } else {
            (*ctx).ram_enabled = u8::from(i32::from(value) & 0xf == 0xa);
        }
    }
}

#[inline(always)]
unsafe fn write_mbc3(ctx: *mut GBContext, addr: u16, value: u8) {
    if i32::from(addr) < 0x2000 {
        (*ctx).ram_enabled = u8::from(i32::from(value) & 0xf == 0xa);
    } else if i32::from(addr) < 0x4000 {
        (*ctx).rom_bank_low = (i32::from(value) & 0x7f) as u8;
        (*ctx).rom_bank = gb_resolve_rom_bank(ctx, 0x4000);
    } else if i32::from(addr) < 0x6000 {
        if value as i32 <= 0x3 {
            (*ctx).rtc_mode = 0;
            (*ctx).ram_bank = value;
        }
        if (0x8..=0xc).contains(&value) {
            (*ctx).rtc_mode = 1;
            (*ctx).rtc_reg = value;
        }
    } else {
        latch_mbc3(ctx, value);
    }
}
#[inline(always)]
unsafe fn latch_mbc3(ctx: *mut GBContext, value: u8) {
    if (*ctx).rtc.latch_state == 0 && value as i32 == 0 {
        (*ctx).rtc.latch_state = 1;
    } else if (*ctx).rtc.latch_state as i32 == 1 && value as i32 == 1 {
        (*ctx).rtc.latch_state = 0;
        (*ctx).rtc.latched_s = (*ctx).rtc.s;
        (*ctx).rtc.latched_m = (*ctx).rtc.m;
        (*ctx).rtc.latched_h = (*ctx).rtc.h;
        (*ctx).rtc.latched_dl = (*ctx).rtc.dl;
        (*ctx).rtc.latched_dh = (*ctx).rtc.dh;
    } else {
        (*ctx).rtc.latch_state = 0;
    }
}

#[inline(always)]
unsafe fn write_mbc5(ctx: *mut GBContext, addr: u16, value: u8) {
    if i32::from(addr) < 0x2000 {
        (*ctx).ram_enabled = u8::from(i32::from(value) & 0xf == 0xa);
    } else if i32::from(addr) < 0x3000 {
        (*ctx).rom_bank_low = value;
        (*ctx).rom_bank = gb_resolve_rom_bank(ctx, 0x4000);
    } else if i32::from(addr) < 0x4000 {
        (*ctx).rom_bank_upper = (i32::from(value) & 0x1) as u8;
        (*ctx).rom_bank = gb_resolve_rom_bank(ctx, 0x4000);
    } else if i32::from(addr) < 0x6000 {
        (*ctx).ram_bank = (i32::from(value) & 0xf) as u8;
    }
}
