#[inline(always)]
unsafe fn stub_inc_dec(ctx: *mut GBContext, addr: u16, opcode: u8) -> u8 {
    match opcode {
        0x04 => (*ctx).bc.bytes_mut().b = gb_inc8(ctx, (*ctx).bc.bytes().b),
        0x05 => (*ctx).bc.bytes_mut().b = gb_dec8(ctx, (*ctx).bc.bytes().b),
        0x0c => (*ctx).bc.bytes_mut().c = gb_inc8(ctx, (*ctx).bc.bytes().c),
        0x0d => (*ctx).bc.bytes_mut().c = gb_dec8(ctx, (*ctx).bc.bytes().c),
        0x14 => (*ctx).de.bytes_mut().d = gb_inc8(ctx, (*ctx).de.bytes().d),
        0x15 => (*ctx).de.bytes_mut().d = gb_dec8(ctx, (*ctx).de.bytes().d),
        0x1c => (*ctx).de.bytes_mut().e = gb_inc8(ctx, (*ctx).de.bytes().e),
        0x1d => (*ctx).de.bytes_mut().e = gb_dec8(ctx, (*ctx).de.bytes().e),
        0x24 => (*ctx).hl.bytes_mut().h = gb_inc8(ctx, (*ctx).hl.bytes().h),
        0x25 => (*ctx).hl.bytes_mut().h = gb_dec8(ctx, (*ctx).hl.bytes().h),
        0x2c => (*ctx).hl.bytes_mut().l = gb_inc8(ctx, (*ctx).hl.bytes().l),
        0x2d => (*ctx).hl.bytes_mut().l = gb_dec8(ctx, (*ctx).hl.bytes().l),
        0x3c => (*ctx).af.bytes_mut().a = gb_inc8(ctx, (*ctx).af.bytes().a),
        0x3d => (*ctx).af.bytes_mut().a = gb_dec8(ctx, (*ctx).af.bytes().a),
        _ => return 0,
    }
    stub_advance(ctx, addr, 1, 4)
}

#[inline(always)]
unsafe fn stub_load_immediate(ctx: *mut GBContext, addr: u16, opcode: u8) -> u8 {
    let value = gb_read8(ctx, addr.wrapping_add(1));
    match opcode {
        0x06 => (*ctx).bc.bytes_mut().b = value,
        0x0e => (*ctx).bc.bytes_mut().c = value,
        0x16 => (*ctx).de.bytes_mut().d = value,
        0x1e => (*ctx).de.bytes_mut().e = value,
        0x26 => (*ctx).hl.bytes_mut().h = value,
        0x2e => (*ctx).hl.bytes_mut().l = value,
        0x3e => (*ctx).af.bytes_mut().a = value,
        _ => unreachable!(),
    }
    stub_advance(ctx, addr, 2, 8)
}

#[inline(always)]
unsafe fn stub_alu(ctx: *mut GBContext, addr: u16, opcode: u8) -> u8 {
    if opcode == 0xaf {
        gb_xor8(ctx, (*ctx).af.bytes().a);
        return stub_advance(ctx, addr, 1, 4);
    }
    let value = gb_read8(ctx, addr.wrapping_add(1));
    match opcode {
        0xe6 => gb_and8(ctx, value),
        0xee => gb_xor8(ctx, value),
        0xf6 => gb_or8(ctx, value),
        0xfe => gb_cp8(ctx, value),
        _ => unreachable!(),
    }
    stub_advance(ctx, addr, 2, 8)
}

#[inline(always)]
unsafe fn stub_sp_offset(ctx: *mut GBContext, addr: u16, opcode: u8) -> u8 {
    (*ctx).pc = addr.wrapping_add(2);
    if opcode == 0xe8 {
        gbrt_timed_add_sp(ctx, addr.wrapping_add(1));
    } else {
        gbrt_timed_ld_hl_sp_n(ctx, addr.wrapping_add(1));
    }
    1
}
