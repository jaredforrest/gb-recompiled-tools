#[inline]
unsafe fn loop_cpu_blocked(c: *mut GBContext) -> bool {
    i32::from((*c).control.bytes.stopped) != 0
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
}

#[inline]
unsafe fn loop_devices_busy(c: *mut GBContext) -> bool {
    i32::from((*c).dma.pending) != 0
        || i32::from((*c).dma.active) != 0
        || i32::from((*c).hdma.cpu_stall_cycles) != 0
        || i32::from((*c).serial_transfer.active) != 0
        || i32::from((*c).tima_reload_pending) != 0
        || i32::from(*(*c).io.add(7)) & 4 != 0
}
