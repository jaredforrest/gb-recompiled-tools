// DMA reads bypass CPU access restrictions. Source mirroring, bus
// contention and transfer cadence depend on the active hardware model.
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
unsafe extern "C" fn gb_oam_dma_bus_for_addr(addr: u16) -> GBDMABus {
    if (addr as i32) < 0x8000 || addr as i32 >= 0xa000 && (addr as i32) < 0xc000 {
        return GB_DMA_BUS_CARTRIDGE;
    }
    if (addr as i32) < 0xa000 {
        return GB_DMA_BUS_VRAM;
    }
    if addr as i32 >= 0xc000 {
        return GB_DMA_BUS_WRAM;
    }
    return GB_DMA_BUS_NONE;
}
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe extern "C" fn gb_oam_dma_blocks_cpu_addr(ctx: *const GBContext, addr: u16) -> bool {
    if ctx.is_null() {
        return false;
    }
    let startup_bus_block = (*ctx).dma.pending != 0
        && (*ctx).dma.startup_delay <= if gb_is_cgb_hardware(ctx) { 4 } else { 1 };
    if (*ctx).dma.active == 0 && !startup_bus_block {
        return false;
    }
    if addr >= 0xff80 && addr <= 0xfffe {
        return false;
    }
    if addr == 0xff46 {
        return false;
    }
    if !gb_is_cgb_hardware(ctx) {
        if addr >= 0xff00 {
            return false;
        }
        if addr >= 0xfe00 {
            return true;
        }
        let page = if (*ctx).dma.active != 0 {
            (*ctx).dma.active_source_high
        } else {
            (*ctx).dma.source_high
        };
        let source_bus = gb_oam_dma_bus_for_addr(u16::from(page) << 8);
        let address_bus: GBDMABus = gb_oam_dma_bus_for_addr(addr);
        if source_bus == GB_DMA_BUS_VRAM {
            return address_bus == GB_DMA_BUS_VRAM;
        }
        return address_bus == GB_DMA_BUS_CARTRIDGE || address_bus == GB_DMA_BUS_WRAM;
    }
    if addr >= 0xfe00 {
        return false;
    }
    let page = if (*ctx).dma.active != 0 {
        (*ctx).dma.active_source_high
    } else {
        (*ctx).dma.source_high
    };
    gb_oam_dma_bus_for_addr(addr) == gb_oam_dma_bus_for_addr(u16::from(page) << 8)
}

unsafe extern "C" fn gb_dma_advance_active(ctx: *mut GBContext, mut cycles: u32) {
    let left = u32::from((*ctx).dma.cycles_remaining);
    // DMG keeps the final source byte on the bus for one more M-cycle.
    let tail = if gb_is_cgb_hardware(ctx) { 0 } else { 4 };
    let pos = u32::from((*ctx).dma.progress);
    let page = u32::from((*ctx).dma.active_source_high);
    if cycles != 0
        && (*ctx).dma.active != 0
        && page >= 0xc0
        && page < 0xe0
        && (*ctx).wram_bank as i32 == 1
        && !(*ctx).wram.is_null()
        && pos <= 160
        && left != 0
        && (left.saturating_sub(tail) + 3) / 4 == 160 - pos
    {
        let remain = left.saturating_sub(cycles);
        let end = 160 - (remain.saturating_sub(tail) + 3) / 4;
        if end > pos {
            super::ppu::invalidate_objects();
            let source = (*ctx).wram.add(((page - 0xc0) << 8) as usize);
            // SAFETY: WRAM and OAM are separate allocations. Bank 1 makes
            // these WRAM pages contiguous. The phase check above bounds
            // the completed byte interval to pos..end within 160 bytes.
            core::ptr::copy_nonoverlapping(
                source.add(pos as usize),
                (*ctx).oam.add(pos as usize),
                (end - pos) as usize,
            );
        }
        (*ctx).dma.progress = end as u8;
        (*ctx).dma.cycles_remaining = remain as u16;
        if remain == 0 {
            (*ctx).dma.active = 0;
        }
        return;
    }
    while cycles > 0 && (*ctx).dma.active != 0 {
        let mut until_byte = u32::from((*ctx).dma.cycles_remaining) % 4;
        if until_byte == 0 {
            until_byte = 4;
        }
        let byte_cycles = cycles.min(until_byte);
        cycles = cycles.wrapping_sub(byte_cycles);
        (*ctx).dma.cycles_remaining =
            ((*ctx).dma.cycles_remaining as u32).wrapping_sub(byte_cycles) as u16;
        if ((*ctx).dma.progress as i32) < 160 && (*ctx).dma.cycles_remaining as i32 % 4 == 0 {
            let src_addr =
                u16::from((*ctx).dma.active_source_high) << 8 | u16::from((*ctx).dma.progress);
            let byte = gb_direct_read_oam_dma_source(ctx, src_addr);
            super::ppu::invalidate_objects();
            *(*ctx).oam.add(usize::from((*ctx).dma.progress)) = byte;
            (*ctx).dma.progress = (*ctx).dma.progress.wrapping_add(1);
        }
        if (*ctx).dma.cycles_remaining == 0 {
            (*ctx).dma.active = 0;
        }
    }
}
unsafe extern "C" fn gb_dma_tick(ctx: *mut GBContext, mut cycles: u32) {
    if (*ctx).dma.pending != 0 && (*ctx).dma.startup_delay != 0 {
        // Only the CGB continues the old transfer during restart latency.
        let startup_cycles = cycles.min(u32::from((*ctx).dma.startup_delay));
        if (*ctx).dma.active != 0 && gb_is_cgb_hardware(ctx) {
            gb_dma_advance_active(ctx, startup_cycles);
        }
        (*ctx).dma.startup_delay =
            ((*ctx).dma.startup_delay as u32).wrapping_sub(startup_cycles) as u8;
        cycles = cycles.wrapping_sub(startup_cycles);
        if (*ctx).dma.startup_delay != 0 {
            return;
        }
        (*ctx).dma.pending = 0;
        (*ctx).dma.active = 1;
        (*ctx).dma.active_source_high = (*ctx).dma.source_high;
        (*ctx).dma.progress = 0;
        (*ctx).dma.cycles_remaining = if gb_is_cgb_hardware(ctx) { 640 } else { 644 };
        // On DMG the startup edge itself commits byte zero. Account for
        // it here, then hold the bus through the final four clocks.
        if !gb_is_cgb_hardware(ctx) {
            cycles += 4;
        }
    }
    if cycles > 0 && (*ctx).dma.active != 0 {
        gb_dma_advance_active(ctx, cycles);
    }
}
