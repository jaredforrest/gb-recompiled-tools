// Only the emulation core accesses this window. span is the original
// reservation. safe_ticks counts down until the next observable boundary.
// Commit the difference exactly once before servicing another device.

static mut s3_cpu: CpuWindow = CpuWindow {
    owner: core::ptr::null_mut(),
    dispatch: core::ptr::null_mut(),
    span: 0,
    vram_safe: false,
};
static mut repeat_stage: u32 = 0;
#[inline]
unsafe extern "C" fn s3_commit(c: *mut GBContext) {
    repeat_stage = 0;
    if s3_cpu.owner != c {
        return;
    }
    #[cfg(ppu_window)]
    finish_prefix(c);
    #[cfg(video_events)]
    if video_events::active() { video_events::join(c); }
    let elapsed = s3_cpu.span.wrapping_sub((*c).safe_ticks);
    (*c).safe_ticks = 0;
    s3_cpu.span = (*c).safe_ticks;
    if elapsed != 0 {
        s3_tick_devices(c, elapsed);
    }
}
#[inline]
unsafe extern "C" fn s3_leave(c: *mut GBContext) {
    if s3_cpu.owner == c {
        commit_at!(c, app::barriers::LEAVE);
        s3_cpu.owner = core::ptr::null_mut();
    }
}
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe fn s3_window(c: *mut GBContext) -> u32 {
    let p = (*c).ppu.cast::<GBPPU>();
    if p.is_null()
        || (*c).control.bytes.stopped != 0
        || (*c).frame_done | (*c).halted | (*c).halt_bug | (*c).stop_mode_active | (*c).ime_pending
            != 0
        || (*c).dma.pending
            | (*c).dma.active
            | (*c).serial_transfer.active as u8
            | (*c).tima_reload_pending
            != 0
        || (*c).hdma.cpu_stall_cycles != 0
        || (*c).last_sync_cycles != (*c).cycles
    {
        return 0;
    }
    let io = (*c).io;
    // With IME clear a pending IRQ cannot interrupt the window. HALT
    // leaves it, EI flushes through ime_pending and RETI commits before
    // setting IME. Reads and writes of IE/IF still synchronize the bus.
    if *io.add(7) & 4 != 0 || ((*c).ime != 0 && *io.add(0x80) & *io.add(15) & 31 != 0) {
        return 0;
    }
    let span = interrupt_window(c, p);
    if (*c).run_cycle_budget == 0 {
        return span;
    }
    let used = (*c).cycles.wrapping_sub((*c).run_cycle_budget_start);
    span.min((*c).run_cycle_budget.saturating_sub(used))
}
unsafe extern "C" fn s3_enter(c: *mut GBContext) {
    if compatible_window_cartridge(c)
        && (*c).cgb_double_speed == 0
        && (*c).control.bytes.single_step_mode == 0
        && (*c).trace_file.is_null()
        && (*c).ppu_trace_file.is_null()
        && !(*c).trace_entries_enabled
        && !gbrt_trace_enabled
        && gbrt_instruction_limit == 0
        && !gbrt_test_breakpoint_enabled
        && !gbrt_force_eager_audio
        && !gbrt_force_scalar_timer
        && !gbrt_benchmark_fast_tick_enabled
    {
        s3_cpu.owner = c;
        (*c).safe_ticks = s3_window(c);
        s3_cpu.span = (*c).safe_ticks;
    }
}
#[inline(always)]
unsafe extern "C" fn s3_take(c: *mut GBContext, n: u32) -> bool {
    if s3_cpu.owner != c || (*c).safe_ticks <= n || (*c).ime_pending != 0 {
        return false;
    }
    (*c).safe_ticks = (*c).safe_ticks.wrapping_sub(n);
    #[cfg(video_events)]
    video_events::advance(c);
    #[cfg(ppu_window)]
    if s3_cpu.span.wrapping_sub((*c).safe_ticks) >= 2048 && VIDEO_PREFIX == 0 {
        publish_prefix(c, s3_cpu.span.wrapping_sub((*c).safe_ticks));
    }
    true
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_tick(c: *mut GBContext, n: u32) {
    if s3_cpu.owner == c {
        if s3_take(c, n) {
            return;
        }
        if n == 1 && s3_cpu.span == 0 && (*c).safe_ticks == 0 {
            let left: u32 = s3_window(c);
            if left > 1 {
                s3_cpu.span = left;
                (*c).safe_ticks = left.wrapping_sub(1);
                return;
            }
        }
        let pending_ime = (*c).ime_pending;
        (*c).ime_pending = 0;
        commit_at!(c, app::barriers::LIMIT);
        (*c).ime_pending = pending_ime;
        s3_tick_devices(c, n);
        (*c).safe_ticks = s3_window(c);
        s3_cpu.span = (*c).safe_ticks;
    } else {
        s3_tick_devices(c, n);
    };
}

#[inline]
unsafe fn display_window(p: *mut GBPPU) -> u32 {
    let line = u32::from((*p).scanline);
    let elapsed = (*p).mode_cycles;
    match line {
        // DMG lines reserve 80 OAM dots plus 376 shared between
        // drawing and HBlank. A longer draw can only delay VBlank.
        // s3_take requires strictly more ticks than the instruction
        // consumes. Memory-mapped observations still force a commit.
        0..=143 => {
            let remaining = match (*p).mode {
                PPU_MODE_OAM => 456,
                PPU_MODE_DRAW => 376,
                PPU_MODE_HBLANK => u32::from((*p).hblank_length),
                _ => return 0,
            };
            (143 - line) * 456 + remaining.saturating_sub(elapsed)
        }
        144..=153 if (*p).mode == PPU_MODE_VBLANK => {
            let end = (154 - line) * 456;
            if elapsed >= end {
                return 0;
            }
            s3_cpu.vram_safe = true;
            end - elapsed
        }
        _ => 0,
    }
}

#[inline]
unsafe fn compatible_window_cartridge(c: *mut GBContext) -> bool {
    (*c).config.model == GB_MODEL_DMG
        && (*c).mbc_type == 0x13
        && (*c).rom_size == 1048576
        && (*c).data_mod_state.is_null()
        && !(*c).rom.is_null()
        && *(*c).rom.add(0x147) == 0x13
}

#[inline(always)]
unsafe fn interrupt_window(c: *mut GBContext, p: *mut GBPPU) -> u32 {
    let io = (*c).io;
    let lcd = (*p).lcdc & 0x80 != 0;
    s3_cpu.vram_safe = !lcd
        && (*p).lcd_startup_phase == 0
        && !gb_ppu_blocks_cpu_vram_read(c)
        && *io.add(0x41) & 3 != 3;
    let stat = (*c).ime != 0 && *io.add(0x80) & 2 != 0;
    if !lcd && stat {
        return 0;
    }
    if !lcd {
        return 8192;
    }
    if (*p).lcd_startup_phase != 0 {
        return 0;
    }
    let limit = display_window(p);
    if !stat {
        return limit;
    }
    // Once mode 3 is visible, at most one pixel can leave the
    // FIFO per dot. Stalls can only postpone the HBlank edge.
    let edge = if (*p).mode == PPU_MODE_DRAW && (*p).visible_mode == PPU_MODE_DRAW as u8 {
        160u32.saturating_sub((*p).draw_x as u32)
    } else {
        ppu_cycles_until_next_event(p, c)
    };
    limit.min(edge)
}

#[cfg(ppu_window)]
include!("ppu_window.rs");
