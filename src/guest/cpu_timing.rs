// Timed CPU operations. Stack bytes can cross a bus or event boundary.

#[no_mangle]
pub unsafe extern "C" fn gb_push16(ctx: *mut GBContext, value: u16) {
    (*ctx).sp = (*ctx).sp.wrapping_sub(2);
    gb_write16(ctx, (*ctx).sp, value);
}
#[no_mangle]
pub unsafe extern "C" fn gb_pop16(ctx: *mut GBContext) -> u16 {
    let val: u16 = gb_read16(ctx, (*ctx).sp);
    (*ctx).sp = (*ctx).sp.wrapping_add(2);
    return val;
}
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn gbrt_timed_stack_write16(
    ctx: *mut GBContext,
    value: u16,
    leading_cycles: u8,
    commit_pc: bool,
    target_pc: u16,
) {
    if ((*ctx).sp as u32).wrapping_sub(0xc002) <= 0x1ffe
        && (*ctx).wram_bank as i32 == 1
        && s3_take(ctx, (leading_cycles as u32).wrapping_add(8)) as i32 != 0
    {
        (*ctx).sp = (*ctx).sp.wrapping_sub(2);
        let dst: *mut u8 = (*ctx).wram.offset(((*ctx).sp as i32 - 0xc000) as isize);
        *dst.add(1) = (value as i32 >> 8) as u8;
        *dst.add(0) = value as u8;
        if commit_pc {
            (*ctx).pc = target_pc;
        }
        return;
    }
    gb_tick(ctx, (leading_cycles as u32).wrapping_sub(4));
    gbrt_trigger_oam_bug_write(ctx, (*ctx).sp);
    gb_tick(ctx, 4);
    (*ctx).sp = (*ctx).sp.wrapping_sub(1);
    gbrt_trigger_oam_bug_write(ctx, (*ctx).sp);
    gb_tick(ctx, 3);
    gbrt_write8_impl(ctx, (*ctx).sp, (value as i32 >> 8) as u8, false);
    gb_tick(ctx, 1);
    (*ctx).sp = (*ctx).sp.wrapping_sub(1);
    gbrt_trigger_oam_bug_write(ctx, (*ctx).sp);
    gb_tick(ctx, 3);
    gbrt_write8_impl(ctx, (*ctx).sp, value as u8, false);
    if commit_pc {
        (*ctx).pc = target_pc;
    }
    gb_tick(ctx, 1);
}
unsafe extern "C" fn gbrt_timed_stack_read16(
    ctx: *mut GBContext,
    leading_cycles: u8,
    commit_pc: bool,
) -> u16 {
    if ((*ctx).sp as u32).wrapping_sub(0xc000) <= 0x1ffe
        && (*ctx).wram_bank as i32 == 1
        && s3_take(ctx, (leading_cycles as u32).wrapping_add(8)) as i32 != 0
    {
        let src: *const u8 = (*ctx).wram.offset(((*ctx).sp as i32 - 0xc000) as isize);
        let data: u16 = u16::from_le_bytes([*src, *src.add(1)]);
        (*ctx).sp = (*ctx).sp.wrapping_add(2);
        if commit_pc {
            (*ctx).pc = data;
        }
        return data;
    }
    gb_tick(ctx, leading_cycles as u32);
    // A stack access may straddle memory regions. Sample each byte
    // before its final tick and preserve OAM bus side effects.
    let low_address = (*ctx).sp;
    gbrt_trigger_oam_bug_read(ctx, low_address);
    gb_tick(ctx, 3);
    let low: u8 = gbrt_read8_impl(ctx, low_address, false) as u8;
    (*ctx).sp = (*ctx).sp.wrapping_add(1);
    gb_tick(ctx, 1);
    let high_address: u16 = (*ctx).sp;
    gbrt_trigger_oam_bug_read(ctx, high_address);
    gb_tick(ctx, 3);
    let high: u8 = gbrt_read8_impl(ctx, high_address, false) as u8;
    (*ctx).sp = (*ctx).sp.wrapping_add(1);
    let value: u16 = u16::from_le_bytes([low, high]);
    if commit_pc {
        (*ctx).pc = value;
    }
    gb_tick(ctx, 1);
    return value;
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gbrt_timed_push16(ctx: *mut GBContext, value: u16) {
    gbrt_timed_stack_write16(ctx, value, 8, false, 0);
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gbrt_timed_pop16(ctx: *mut GBContext) -> u16 {
    return gbrt_timed_stack_read16(ctx, 4, false);
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gbrt_timed_inc16(ctx: *mut GBContext, value: *mut u16) {
    if *value as i32 >> 8 != 0xfe && s3_take(ctx, 8) as i32 != 0 {
        *value = (*value).wrapping_add(1);
        return;
    }
    let address_bus: u16 = *value;
    gb_tick(ctx, 4);
    gbrt_trigger_oam_bug_write(ctx, address_bus);
    *value = (*value).wrapping_add(1);
    gb_tick(ctx, 4);
}
#[no_mangle]
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
pub unsafe extern "C" fn gbrt_timed_dec16(ctx: *mut GBContext, value: *mut u16) {
    if *value as i32 >> 8 != 0xfe && s3_take(ctx, 8) as i32 != 0 {
        *value = (*value).wrapping_sub(1);
        return;
    }
    let address_bus: u16 = *value;
    gb_tick(ctx, 4);
    gbrt_trigger_oam_bug_write(ctx, address_bus);
    *value = (*value).wrapping_sub(1);
    gb_tick(ctx, 4);
}
#[no_mangle]
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
pub unsafe extern "C" fn gbrt_timed_hl_read_auto(ctx: *mut GBContext, delta: i8) -> u8 {
    if ((*ctx).hl.word as i32) < 0x8000 && s3_take(ctx, 8) as i32 != 0 {
        let addr: u16 = (*ctx).hl.word;
        (*ctx).hl.word = (*ctx).hl.word.wrapping_add_signed(i16::from(delta));
        return reserved_rom(ctx, addr);
    }
    let ram: *mut u8 = hot_ram(ctx, (*ctx).hl.word);
    if !ram.is_null() && ((*ctx).hl.word as i32) < 0xe000 && s3_take(ctx, 8) as i32 != 0 {
        (*ctx).hl.word = (*ctx).hl.word.wrapping_add_signed(i16::from(delta));
        return *ram;
    }
    let address_bus: u16 = (*ctx).hl.word;
    gb_tick(ctx, 4);
    (*ctx).hl.word = (*ctx).hl.word.wrapping_add_signed(i16::from(delta));
    gbrt_trigger_oam_bug_read(ctx, address_bus);
    if matches!(address_bus, 0xff41 | 0xff44) {
        return gbrt_timed_bus_read8(ctx, address_bus, 3);
    }
    gb_tick(ctx, 3);
    let value: u8 = gbrt_read8_impl(ctx, address_bus, false) as u8;
    gb_tick(ctx, 1);
    return value;
}
#[no_mangle]
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
pub unsafe extern "C" fn gbrt_timed_hl_write_auto(ctx: *mut GBContext, value: u8, delta: i8) {
    let ram: *mut u8 = hot_ram(ctx, (*ctx).hl.word);
    if !ram.is_null() && ((*ctx).hl.word as i32) < 0xe000 && s3_take(ctx, 8) as i32 != 0 {
        (*ctx).hl.word = (*ctx).hl.word.wrapping_add_signed(i16::from(delta));
        *ram = value;
        return;
    }
    let address_bus: u16 = (*ctx).hl.word;
    gb_tick(ctx, 4);
    (*ctx).hl.word = (*ctx).hl.word.wrapping_add_signed(i16::from(delta));
    gbrt_trigger_oam_bug_write(ctx, address_bus);
    if matches!(address_bus, 0xff43 | 0xff47..=0xff49) {
        gbrt_timed_bus_write8(ctx, address_bus, value, 3);
        return;
    }
    gb_tick(ctx, 3);
    gbrt_write8_impl(ctx, address_bus, value, false);
    gb_tick(ctx, 1);
}
// The immediate is signed for the address, unsigned for low-byte flags.
#[inline(always)]
fn sp_offset(cpu: &mut GBContext, offset: i8) -> u16 {
    let displacement = i32::from(offset);
    cpu.f_z = 0;
    cpu.f_n = 0;
    cpu.f_h = u8::from((i32::from(cpu.sp) & 15) + (displacement & 15) > 15);
    cpu.f_c = u8::from((i32::from(cpu.sp) & 255) + (displacement & 255) > 255);
    (i32::from(cpu.sp) + displacement) as u16
}
#[no_mangle]
pub unsafe extern "C" fn gb_add_sp(ctx: *mut GBContext, off: i8) {
    (*ctx).sp = sp_offset(&mut *ctx, off);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_timed_add_sp(ctx: *mut GBContext, immediate_addr: u16) {
    gb_tick(ctx, 7);
    let offset: i8 = gb_read8(ctx, immediate_addr) as i8;
    gb_tick(ctx, 9);
    gb_add_sp(ctx, offset);
}
#[no_mangle]
pub unsafe extern "C" fn gb_ld_hl_sp_n(ctx: *mut GBContext, off: i8) {
    (*ctx).hl.word = sp_offset(&mut *ctx, off);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_timed_ld_hl_sp_n(ctx: *mut GBContext, immediate_addr: u16) {
    gb_tick(ctx, 7);
    let offset: i8 = gb_read8(ctx, immediate_addr) as i8;
    gb_tick(ctx, 5);
    gb_ld_hl_sp_n(ctx, offset);
}
#[no_mangle]
pub unsafe extern "C" fn gb_ret(ctx: *mut GBContext) {
    (*ctx).pc = gb_pop16(ctx);
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gbrt_timed_call(ctx: *mut GBContext, target: u16, return_address: u16) {
    gbrt_timed_stack_write16(ctx, return_address, 16, true, target);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_timed_call_after_imm16(
    ctx: *mut GBContext,
    target: u16,
    return_address: u16,
) {
    gbrt_timed_stack_write16(ctx, return_address, 4, true, target);
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gbrt_timed_ret(ctx: *mut GBContext) {
    if ((*ctx).sp as u32).wrapping_sub(0xc000) <= 0x1ffe
        && (*ctx).wram_bank as i32 == 1
        && s3_take(ctx, 16) as i32 != 0
    {
        let src: *const u8 = (*ctx).wram.offset(((*ctx).sp as i32 - 0xc000) as isize);
        (*ctx).pc = u16::from_le_bytes([*src, *src.add(1)]);
        (*ctx).sp = (*ctx).sp.wrapping_add(2);
        return;
    }
    gbrt_timed_stack_read16(ctx, 4, true);
    gb_tick(ctx, 4);
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gbrt_timed_ret_cc(ctx: *mut GBContext) {
    if ((*ctx).sp as u32).wrapping_sub(0xc000) <= 0x1ffe
        && (*ctx).wram_bank as i32 == 1
        && s3_take(ctx, 20) as i32 != 0
    {
        let src: *const u8 = (*ctx).wram.offset(((*ctx).sp as i32 - 0xc000) as isize);
        (*ctx).pc = u16::from_le_bytes([*src, *src.add(1)]);
        (*ctx).sp = (*ctx).sp.wrapping_add(2);
        return;
    }
    gbrt_timed_stack_read16(ctx, 8, true);
    gb_tick(ctx, 4);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_timed_reti(ctx: *mut GBContext) {
    gbrt_timed_ret(ctx);
    s3_commit(ctx);
    (*ctx).ime = 1;
    (*ctx).ime_pending = 0;
    if *(*ctx).io.add(0xf) as i32 & *(*ctx).io.add(0x80) as i32 & 0x1f != 0 {
        (*ctx).control.bytes.stopped = 1;
    }
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gbrt_timed_jump(ctx: *mut GBContext, target: u16, instruction_cycles: u8) {
    if s3_take(ctx, instruction_cycles as u32) {
        (*ctx).pc = target;
        return;
    }
    if instruction_cycles as i32 == 0 {
        (*ctx).pc = target;
        return;
    }
    gb_tick(ctx, (instruction_cycles as u32).wrapping_sub(1));
    (*ctx).pc = target;
    gb_tick(ctx, 1);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_jump_hl(ctx: *mut GBContext) {
    (*ctx).pc = (*ctx).hl.word;
}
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
    if (*ctx).cgb_double_speed as i32 != 0
        || (*ctx).dma.pending as i32 != 0
        || (*ctx).dma.active as i32 != 0
        || (*ctx).serial_transfer.active as i32 != 0
        || *(*ctx).io.add(0x7) as i32 & 0x4 != 0
        || (*ctx).tima_reload_pending as i32 > 0
        || *(*ctx).io.add(0x40) as i32 & 0x80 == 0
    {
        return false;
    }
    let ppu: *const GBPPU = (*ctx).ppu as *const GBPPU;
    let mut line_progress: u32 = 0;
    match (*ppu).mode as u32 {
        2 => {
            line_progress = (*ppu).mode_cycles;
        }
        3 => {
            line_progress = 80u32.wrapping_add((*ppu).mode_cycles);
        }
        0 => {
            line_progress =
                ((80 + (*ppu).mode3_length as i32) as u32).wrapping_add((*ppu).mode_cycles);
        }
        _ => return false,
    }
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
