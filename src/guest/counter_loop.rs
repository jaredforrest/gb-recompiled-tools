// Recognized delay and fill loops consume 40 T cycles per taken iteration. Leave the final branch to the guest.
unsafe fn batch_counter(c: *mut GBContext, fill: i32) {
    s3_commit(c);
    let p: *mut GBPPU = (*c).ppu as *mut GBPPU;
    let count: u32 = (if fill != 0 {
        i32::from((*c).bc.word)
    } else {
        i32::from((*c).de.word)
    }) as u32;
    if count < 3
        || count >= 0xfe00
        || p.is_null()
        || (*c).config.model != GB_MODEL_DMG
        || i32::from((*c).control.bytes.stopped) != 0
        || i32::from((*c).frame_done) != 0
        || i32::from((*c).control.bytes.single_step_mode) != 0
        || i32::from((*c).halt_bug) != 0
        || i32::from((*c).halted) != 0
        || i32::from((*c).stop_mode_active) != 0
        || i32::from((*c).ime_pending) != 0
        || i32::from((*c).cgb_double_speed) != 0
        || gbrt_benchmark_fast_tick_enabled as i32 != 0
        || gbrt_instruction_limit != 0
        || gbrt_trace_enabled as i32 != 0
        || (*c).cycles != (*c).last_sync_cycles
        || !(*c).trace_file.is_null()
        || !(*c).ppu_trace_file.is_null()
        || i32::from((*c).dma.pending) != 0
        || i32::from((*c).dma.active) != 0
        || i32::from((*c).hdma.cpu_stall_cycles) != 0
        || i32::from((*c).serial_transfer.active) != 0
        || i32::from((*c).tima_reload_pending) != 0
        || i32::from(*(*c).io.add(7)) & 4 != 0
        || i32::from((*c).ime) != 0
            && i32::from(*(*c).io.add(128)) & (2 | i32::from(*(*c).io.add(15)) & 31) != 0
    {
        return;
    }
    let mut budget: u32 = 40000;
    if i32::from((*p).lcdc) & 0x80 != 0 {
        if i32::from((*p).scanline) >= 143 || i32::from((*p).lcd_startup_phase) != 0 {
            return;
        }
        budget = ((143 - i32::from((*p).scanline)) as u32).wrapping_mul(456);
    }
    if (*c).run_cycle_budget != 0 {
        let used = (*c).cycles.wrapping_sub((*c).run_cycle_budget_start);
        if used >= (*c).run_cycle_budget {
            return;
        }
        let left = (*c).run_cycle_budget.wrapping_sub(used);
        if left < budget {
            budget = left;
        }
    }
    let mut n = budget.wrapping_sub(1).wrapping_div(40);
    if n >= count {
        n = count.wrapping_sub(1);
    }
    if n == 0 {
        return;
    }
    if fill != 0 {
        let addr = (*c).hl.word as u32;
        if addr >= 0xc000 && addr.wrapping_add(n) <= 0xe000 && i32::from((*c).wram_bank) == 1 {
            memset(
                (*c).wram.offset(addr.wrapping_sub(0xc000) as isize) as *mut ::core::ffi::c_void,
                i32::from((*c).de.bytes().d),
                n as size_t,
            );
        } else if addr >= 0xa000 && addr < 0xc000 && s3_cpu.owner == c {
            let dst = loop_ram(c, addr, &raw mut n);
            if dst.is_null() || n == 0 {
                return;
            }
            memset(
                dst as *mut ::core::ffi::c_void,
                i32::from((*c).de.bytes().d),
                n as size_t,
            );
        } else if addr >= 0x8000
            && addr.wrapping_add(n) <= 0xa000
            && i32::from((*p).lcdc) & 0x80 == 0
            && i32::from(*(*c).io.add(0x41)) & 3 != 3
            && i32::from((*c).vram_bank) == 0
        {
            video_changed(c, 8192);
            memset(
                (*c).vram.offset(addr.wrapping_sub(0x8000) as isize) as *mut ::core::ffi::c_void,
                i32::from((*c).de.bytes().d),
                n as size_t,
            );
        } else {
            return;
        }
        (*c).hl.word = ((*c).hl.word as u32).wrapping_add(n) as u16;
        (*c).bc.word = ((*c).bc.word as u32).wrapping_sub(n) as u16;
        (*c).af.bytes_mut().a = (*c).bc.bytes().b;
        gb_or8(c, (*c).bc.bytes().c);
    } else {
        (*c).de.word = ((*c).de.word as u32).wrapping_sub(n) as u16;
        (*c).af.bytes_mut().a = (*c).de.bytes().d;
        gb_or8(c, (*c).de.bytes().e);
    }
    gb_tick(c, (n).wrapping_mul(40));
}
