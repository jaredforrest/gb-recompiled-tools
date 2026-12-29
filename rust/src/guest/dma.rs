// DMA reads bypass CPU access restrictions. Source mirroring, bus
// contention and transfer cadence depend on the active hardware model.
include!("hdma.rs");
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
        return dmg_dma_blocks(ctx, addr);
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

#[inline(always)]
unsafe fn dmg_dma_blocks(ctx: *const GBContext, addr: u16) -> bool {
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

#[inline(always)]
unsafe fn dma_copy_wram(ctx: *mut GBContext, cycles: u32) -> bool {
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
        return true;
    }
    false
}
unsafe extern "C" fn gb_dma_advance_active(ctx: *mut GBContext, mut cycles: u32) {
    if dma_copy_wram(ctx, cycles) {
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
