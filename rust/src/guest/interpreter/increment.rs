#[inline(always)]
unsafe fn increment_low_pairs(ctx: *mut GBContext, opcode: u8, cycles: u8) -> Option<u8> {
    match opcode {
        0x04 => (*ctx).bc.bytes_mut().b = gb_inc8(ctx, (*ctx).bc.bytes().b),
        0x05 => (*ctx).bc.bytes_mut().b = gb_dec8(ctx, (*ctx).bc.bytes().b),
        0x0c => (*ctx).bc.bytes_mut().c = gb_inc8(ctx, (*ctx).bc.bytes().c),
        0x0d => (*ctx).bc.bytes_mut().c = gb_dec8(ctx, (*ctx).bc.bytes().c),
        0x14 => (*ctx).de.bytes_mut().d = gb_inc8(ctx, (*ctx).de.bytes().d),
        0x15 => (*ctx).de.bytes_mut().d = gb_dec8(ctx, (*ctx).de.bytes().d),
        0x1c => (*ctx).de.bytes_mut().e = gb_inc8(ctx, (*ctx).de.bytes().e),
        0x1d => (*ctx).de.bytes_mut().e = gb_dec8(ctx, (*ctx).de.bytes().e),
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn increment_high_pairs(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x24 => (*ctx).hl.bytes_mut().h = gb_inc8(ctx, (*ctx).hl.bytes().h),
        0x25 => (*ctx).hl.bytes_mut().h = gb_dec8(ctx, (*ctx).hl.bytes().h),
        0x2c => (*ctx).hl.bytes_mut().l = gb_inc8(ctx, (*ctx).hl.bytes().l),
        0x2d => (*ctx).hl.bytes_mut().l = gb_dec8(ctx, (*ctx).hl.bytes().l),
        0x3c => (*ctx).af.bytes_mut().a = gb_inc8(ctx, (*ctx).af.bytes().a),
        0x3d => (*ctx).af.bytes_mut().a = gb_dec8(ctx, (*ctx).af.bytes().a),
        0x34 => {
            let target: u16 = (*ctx).hl.word;
            let mut value: u8 = gbrt_timed_bus_read8(ctx, target, cycles.wrapping_sub(5));
            value = gb_inc8(ctx, value);
            gbrt_timed_bus_rmw_write8(ctx, target, value);
            cycles = 0;
        }
        0x35 => {
            let target: u16 = (*ctx).hl.word;
            let mut value: u8 = gbrt_timed_bus_read8(ctx, target, cycles.wrapping_sub(5));
            value = gb_dec8(ctx, value);
            gbrt_timed_bus_rmw_write8(ctx, target, value);
            cycles = 0;
        }
        0x36 => {
            let value: u8 = fetch_byte(ctx);
            interpreter_final_write8(ctx, (*ctx).hl.word, value, &mut cycles);
        }
        _ => unreachable!(),
    }
    Some(cycles)
}
