#[no_mangle]
pub unsafe extern "C" fn ppu_read_register(ppu: *mut GBPPU, addr: u16) -> u8 {
    match addr {
        0xff40 => (*ppu).lcdc,
        0xff41 => (*ppu).stat | 0x80,
        0xff42 => (*ppu).scy,
        0xff43 => (*ppu).scx,
        0xff44 => (*ppu).ly,
        0xff45 => (*ppu).lyc,
        0xff46 => (*ppu).dma,
        0xff47 => (*ppu).bgp,
        0xff48 => (*ppu).obp0,
        0xff49 => (*ppu).obp1,
        0xff4a => (*ppu).wy,
        0xff4b => (*ppu).wx,
        _ => read_palette_register(ppu, addr),
    }
}
#[inline(always)]
unsafe fn read_palette_register(ppu: *mut GBPPU, addr: u16) -> u8 {
    match addr {
        0xff68 => (*ppu).bgpi | 0x40,
        0xff69 if (*ppu).visible_mode != PPU_MODE_DRAW as u8 => {
            (*ppu).bg_palette_ram[usize::from((*ppu).bgpi & 63)]
        }
        0xff6a => (*ppu).obpi | 0x40,
        0xff6b if (*ppu).visible_mode != PPU_MODE_DRAW as u8 => {
            (*ppu).obj_palette_ram[usize::from((*ppu).obpi & 63)]
        }
        _ => 0xff,
    }
}
#[no_mangle]
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
pub unsafe extern "C" fn ppu_write_register(
    ppu: *mut GBPPU,
    ctx: *mut GBContext,
    addr: u16,
    value: u8,
) {
    static mut ppu_write_count: i32 = 0;
    ppu_write_count += 1;
    let old_value = ppu_read_register(ppu, addr);
    match i32::from(addr) {
        0xff40 => write_lcdc(ppu, ctx, value),
        0xff41 => {
            (*ppu).stat = ((*ppu).stat & 7) | (value & 0x78);
            if (*ppu).lcdc as i32 & 0x80 != 0 {
                update_stat(ppu, ctx);
                check_stat_interrupt(
                    ppu,
                    ctx,
                    b"stat-write\0" as *const u8 as *const ::core::ffi::c_char,
                );
            }
        }
        0xff42 => {
            (*ppu).scy = value;
        }
        0xff43 => {
            (*ppu).scx = value;
            if (*ppu).mode == PPU_MODE_DRAW && !ppu_is_cgb_hardware(ctx) {
                if (*ppu).mode_cycles <= 4 {
                    (*ppu).draw_startup = 12 + (value & 7) - (*ppu).mode_cycles as u8;
                    (*ppu).latched_scx = value;
                }
            }
        }
        0xff45 => {
            (*ppu).lyc = value;
            if (*ppu).lcdc as i32 & 0x80 != 0 {
                update_stat(ppu, ctx);
                check_stat_interrupt(
                    ppu,
                    ctx,
                    b"lyc-write\0" as *const u8 as *const ::core::ffi::c_char,
                );
            }
        }
        0xff46..=0xff4b => write_line_register(ppu, addr, value),
        0xff68..=0xff6b => write_palette_register(ppu, addr, value),
        _ => {}
    }
    finish_register_write(ppu, ctx, addr, old_value);
}

#[inline(always)]
unsafe fn finish_register_write(ppu: *mut GBPPU, ctx: *mut GBContext, addr: u16, old_value: u8) {
    mirror_register(ppu, ctx, addr);
    gbrt_log_ppu_register_write(
        ctx,
        RegisterWrite {
            addr,
            old_value,
            new_value: ppu_read_register(ppu, addr),
            ly: (*ppu).ly,
            mode: (*ppu).mode as u8,
        },
    );
}

#[inline(always)]
unsafe fn mirror_register(ppu: *mut GBPPU, ctx: *mut GBContext, addr: u16) {
    if ctx.is_null() {
        return;
    }
    let reg = match addr {
        0xff40..=0xff4b | 0xff68 | 0xff6a => addr,
        0xff69 | 0xff6b => addr - 1,
        _ => return,
    };
    *(*ctx).io.add(usize::from(reg - 0xff00)) = ppu_read_register(ppu, reg);
}

#[inline(always)]
unsafe fn write_line_register(ppu: *mut GBPPU, addr: u16, value: u8) {
    match i32::from(addr) {
        0xff46 => {
            (*ppu).dma = value;
        }
        0xff47 => {
            (*ppu).bgp = value;
        }
        0xff48 => {
            (*ppu).obp0 = value;
        }
        0xff49 => {
            (*ppu).obp1 = value;
        }
        0xff4a => {
            (*ppu).wy = value;
        }
        0xff4b => {
            (*ppu).wx = value;
        }
        _ => {}
    }
}

#[inline(always)]
unsafe fn write_palette_register(ppu: *mut GBPPU, addr: u16, value: u8) {
    match i32::from(addr) {
        0xff68 => {
            (*ppu).bgpi = (value as i32 & 0xbf) as u8;
        }
        0xff69 => {
            let index: u8 = ((*ppu).bgpi as i32 & 0x3f) as u8;
            if (*ppu).mode as u32 != PPU_MODE_DRAW as u32 {
                (*ppu).bg_palette_ram[index as usize] = value;
            }
            if (*ppu).bgpi as i32 & 0x80 != 0 {
                (*ppu).bgpi = ((*ppu).bgpi as i32 & 0x80 | index as i32 + 1 & 0x3f) as u8;
            }
        }
        0xff6a => {
            (*ppu).obpi = (value as i32 & 0xbf) as u8;
        }
        0xff6b => {
            let index_0: u8 = ((*ppu).obpi as i32 & 0x3f) as u8;
            if (*ppu).mode as u32 != PPU_MODE_DRAW as u32 {
                (*ppu).obj_palette_ram[index_0 as usize] = value;
            }
            if (*ppu).obpi as i32 & 0x80 != 0 {
                (*ppu).obpi = ((*ppu).obpi as i32 & 0x80 | index_0 as i32 + 1 & 0x3f) as u8;
            }
        }
        _ => {}
    }
}
