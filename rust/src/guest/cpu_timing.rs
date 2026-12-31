include!("cpu_timing/stack.rs");
include!("cpu_timing/arithmetic_and_jumps.rs");
#[no_mangle]
pub unsafe extern "C" fn gbrt_fast_forward_visible_ly_wait(
    ctx: *mut GBContext,
    target_ly: u8,
    miss_iteration_cycles: u32,
    hit_iteration_cycles: u32,
) -> bool {
    if ctx.is_null()
        || (*ctx).ppu.is_null()
        || target_ly as i32 >= 144
        || miss_iteration_cycles == 0
        || hit_iteration_cycles == 0
    {
        return false;
    }
    if ly_wait_blocked(ctx) {
        return false;
    }
    let ppu: *const GBPPU = (*ctx).ppu as *const GBPPU;
    let line_progress = match (*ppu).mode {
        2 => (*ppu).mode_cycles,
        3 => 80u32.wrapping_add((*ppu).mode_cycles),
        0 => (80 + u32::from((*ppu).mode3_length)).wrapping_add((*ppu).mode_cycles),
        _ => return false,
    };
    if line_progress >= 456 || (*ppu).ly as i32 >= 144 {
        return false;
    }
    if (target_ly as i32) < (*ppu).ly as i32 {
        return false;
    }
    let frame_pos: u32 = ((*ppu).ly as u32)
        .wrapping_mul(456)
        .wrapping_add(line_progress);
    let target_start: u32 = (target_ly as u32).wrapping_mul(456);
    let target_end: u32 = target_start.wrapping_add(456);
    let mut cycles_until_hit: u32 = 0;
    if frame_pos < target_start {
        cycles_until_hit = target_start
            .wrapping_sub(frame_pos)
            .wrapping_add(miss_iteration_cycles)
            .wrapping_sub(1)
            .wrapping_div(miss_iteration_cycles)
            .wrapping_mul(miss_iteration_cycles);
        if frame_pos.wrapping_add(cycles_until_hit) >= target_end {
            return false;
        }
    }
    (*ctx).af.bytes_mut().a = target_ly;
    (*ctx).f_z = 1;
    (*ctx).f_n = 1;
    (*ctx).f_h = 0;
    (*ctx).f_c = 0;
    gb_tick(ctx, cycles_until_hit.wrapping_add(hit_iteration_cycles));
    return (*ctx).control.bytes.stopped == 0;
}
#[no_mangle]
pub unsafe extern "C" fn gb_rst(ctx: *mut GBContext, vec: u8) {
    gb_push16(ctx, (*ctx).pc);
    (*ctx).pc = vec as u16;
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_timed_rst(ctx: *mut GBContext, vec: u8, return_address: u16) {
    gbrt_timed_stack_write16(ctx, return_address, 8, true, vec as u16);
}

#[inline]
unsafe fn ly_wait_blocked(ctx: *mut GBContext) -> bool {
    #[cfg(ppu_window)]
    if VIDEO_PREFIX != 0 { return false; }
    #[cfg(video_events)]
    if video_events::active() { return true; }
    (*ctx).cgb_double_speed as i32 != 0
        || (*ctx).dma.pending as i32 != 0
        || (*ctx).dma.active as i32 != 0
        || (*ctx).serial_transfer.active as i32 != 0
        || *(*ctx).io.add(0x7) as i32 & 0x4 != 0
        || (*ctx).tima_reload_pending as i32 > 0
        || *(*ctx).io.add(0x40) as i32 & 0x80 == 0
}
