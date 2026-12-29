unsafe extern "C" fn gb_direct_read_dma_source(ctx: *mut GBContext, addr: u16) -> u8 {
    if addr < 0x8000 {
        let mut rom_offset = 0;
        return if gb_resolve_rom_offset(ctx, addr, &mut rom_offset) {
            gbrt_data_mod_read_rom(ctx, rom_offset, false)
        } else {
            0xff
        };
    }
    if addr < 0xa000 {
        let vram_addr = ((*ctx).vram_bank as u32)
            .wrapping_mul(0x2000)
            .wrapping_add((addr as u32).wrapping_sub(0x8000));
        return if !(*ctx).vram.is_null() {
            *(*ctx).vram.add(vram_addr as usize)
        } else {
            0xff
        };
    }
    if addr >= 0xa000 && addr < 0xc000 {
        if (*ctx).eram.is_null() || (*ctx).eram_size == 0 || (*ctx).ram_enabled == 0 {
            return 0xff;
        }
        return *(*ctx).eram.offset(gb_eram_index(ctx, addr) as isize);
    }
    if addr >= 0xc000 && addr < 0xd000 {
        return *(*ctx).wram.offset((addr as i32 - 0xc000) as isize);
    }
    if addr >= 0xd000 && addr < 0xe000 {
        return *(*ctx)
            .wram
            .offset(((*ctx).wram_bank as i32 * 0x1000 + (addr as i32 - 0xd000)) as isize);
    }
    if addr >= 0xe000 && addr < 0xfe00 {
        return gb_direct_read_dma_source(ctx, (addr as i32 - 0x2000) as u16);
    }
    0xff
}
unsafe extern "C" fn gb_direct_read_oam_dma_source(ctx: *mut GBContext, mut addr: u16) -> u8 {
    if addr >= 0xe000 {
        if gb_is_cgb_hardware(ctx) {
            return 0xff;
        }
        addr &= !0x2000;
    }
    gb_direct_read_dma_source(ctx, addr)
}
// One CGB block transfers 16 bytes. Stop at the VRAM boundary.
unsafe extern "C" fn gb_hdma_copy_block(ctx: *mut GBContext) {
    if ctx.is_null() || !gb_is_cgb_mode(ctx) || (*ctx).hdma.blocks_remaining == 0 {
        return;
    }
    // Keep the widened loop test for the Xtensa inner copy loop.
    let mut offset = 0u16;
    while i32::from(offset) < 16 {
        let src = (*ctx).hdma.source.wrapping_add(offset);
        let dest = (*ctx).hdma.dest.wrapping_add(offset);
        if dest as i32 >= 0x8000 && (dest as i32) < 0xa000 {
            video_changed(ctx, (dest as i32 - 0x8000) as u32);
            *(*ctx)
                .vram
                .offset(((*ctx).vram_bank as i32 * 0x2000 + (dest as i32 - 0x8000)) as isize) =
                gb_direct_read_dma_source(ctx, src);
        }
        offset += 1;
    }
    (*ctx).hdma.source = (*ctx).hdma.source.wrapping_add(16);
    (*ctx).hdma.dest = (*ctx).hdma.dest.wrapping_add(16);
    if (*ctx).hdma.blocks_remaining != 0 {
        (*ctx).hdma.blocks_remaining = (*ctx).hdma.blocks_remaining.wrapping_sub(1);
    }
    if (*ctx).hdma.blocks_remaining == 0 || (*ctx).hdma.dest as i32 >= 0xa000 {
        (*ctx).hdma.active = 0;
        (*ctx).hdma.hblank_mode = 0;
        (*ctx).hdma.blocks_remaining = 0;
    } else if (*ctx).hdma.hblank_mode != 0 {
        (*ctx).hdma.active = 0;
    }
    gb_hdma_refresh_registers(ctx);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_hdma_hblank(ctx: *mut GBContext) {
    if ctx.is_null() || !gb_is_cgb_mode(ctx) {
        return;
    }
    if (*ctx).hdma.hblank_mode == 0
        || (*ctx).hdma.active != 0
        || (*ctx).halted != 0
        || (*ctx).stop_mode_active != 0
    {
        return;
    }
    (*ctx).hdma.active = 1;
    gb_hdma_copy_block(ctx);
    (*ctx).hdma.cpu_stall_cycles = (*ctx)
        .hdma
        .cpu_stall_cycles
        .wrapping_add(if (*ctx).cgb_double_speed != 0 { 64 } else { 32 });
}
unsafe extern "C" fn gb_hdma_status_read(ctx: *const GBContext) -> u8 {
    if ctx.is_null() || !gb_is_cgb_mode(ctx) {
        return 0xff;
    }
    if (*ctx).hdma.active == 0 && (*ctx).hdma.hblank_mode == 0 && (*ctx).hdma.blocks_remaining == 0
    {
        return 0xff;
    }
    let status = if (*ctx).hdma.active != 0 || (*ctx).hdma.hblank_mode != 0 {
        0
    } else {
        0x80
    };
    status | ((*ctx).hdma.blocks_remaining.wrapping_sub(1) & 0x7f)
}
unsafe fn gb_hdma_refresh_registers(ctx: *mut GBContext) {
    *(*ctx).io.add(0x51) = ((*ctx).hdma.source >> 8) as u8;
    *(*ctx).io.add(0x52) = (*ctx).hdma.source as u8 & 0xf0;
    *(*ctx).io.add(0x53) = ((*ctx).hdma.dest >> 8) as u8 & 0x1f;
    *(*ctx).io.add(0x54) = (*ctx).hdma.dest as u8 & 0xf0;
    *(*ctx).io.add(0x55) = gb_hdma_status_read(ctx);
}
unsafe extern "C" fn gb_hdma_start(ctx: *mut GBContext, value: u8) {
    if ctx.is_null() || !gb_is_cgb_mode(ctx) {
        return;
    }
    if (*ctx).hdma.hblank_mode != 0 && value as i32 & 0x80 == 0 {
        (*ctx).hdma.active = 0;
        (*ctx).hdma.hblank_mode = 0;
        gb_hdma_refresh_registers(ctx);
        return;
    }
    (*ctx).hdma.blocks_remaining = (value & 0x7f) + 1;
    let io = (*ctx).io;
    (*ctx).hdma.source =
        ((u32::from(*io.add(0x51)) << 8) | (u32::from(*io.add(0x52)) & 0xf0)) as u16;
    (*ctx).hdma.dest = (0x8000
        | ((u32::from(*io.add(0x53)) & 31) << 8)
        | (u32::from(*io.add(0x54)) & 0xf0)) as u16;
    (*ctx).hdma.hblank_mode = u8::from(i32::from(value) & 0x80 != 0);
    (*ctx).hdma.active = 1;
    if (*ctx).hdma.hblank_mode == 0 {
        while (*ctx).hdma.active != 0 || (*ctx).hdma.blocks_remaining != 0 {
            gb_hdma_copy_block(ctx);
            gb_tick(ctx, if (*ctx).cgb_double_speed != 0 { 64 } else { 32 });
        }
    } else {
        (*ctx).hdma.active = 0;
    }
    gb_hdma_refresh_registers(ctx);
}
