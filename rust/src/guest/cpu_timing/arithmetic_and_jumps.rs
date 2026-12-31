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
    commit_at!(ctx, app::barriers::RETI);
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
