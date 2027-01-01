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
    stack_store(ctx, (value >> 8) as u8);
    gb_tick(ctx, 1);
    (*ctx).sp = (*ctx).sp.wrapping_sub(1);
    gbrt_trigger_oam_bug_write(ctx, (*ctx).sp);
    gb_tick(ctx, 3);
    stack_store(ctx, value as u8);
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
    let low: u8 = stack_load(ctx, low_address);
    (*ctx).sp = (*ctx).sp.wrapping_add(1);
    gb_tick(ctx, 1);
    let high_address: u16 = (*ctx).sp;
    gbrt_trigger_oam_bug_read(ctx, high_address);
    gb_tick(ctx, 3);
    let high: u8 = stack_load(ctx, high_address);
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

// Resolve each byte after its own strobe. DMA can start between bytes.
#[inline(always)]
unsafe fn stack_store(ctx: *mut GBContext, value: u8) {
    let addr = (*ctx).sp;
    let ram = internal_ram(ctx, addr);
    if ram.is_null() {
        gbrt_write8_impl(ctx, addr, value, false);
    } else {
        *ram = value;
    }
}

#[inline(always)]
unsafe fn stack_load(ctx: *mut GBContext, addr: u16) -> u8 {
    let ram = internal_ram(ctx, addr);
    if ram.is_null() {
        gbrt_read8_impl(ctx, addr, false)
    } else {
        *ram
    }
}

// The interpreter and compiled runtime share this reservation.
#[inline(always)]
pub(super) unsafe fn reserve_ram(ctx: *mut GBContext, addr: u16, leading: u8) -> *mut u8 {
    let ram = internal_ram(ctx, addr);
    if !ram.is_null() && s3_take(ctx, u32::from(leading) + 1) {
        ram
    } else {
        core::ptr::null_mut()
    }
}

// Avoid cartridge RAM here. Probing that mapping can mutate polling state.
#[inline(always)]
unsafe fn internal_ram(ctx: *mut GBContext, addr: u16) -> *mut u8 {
    if cfg!(fast_stack) && matches!(addr, 0xc000..=0xdfff | 0xff80..=0xfffe) {
        hot_ram(ctx, addr)
    } else {
        core::ptr::null_mut()
    }
}
