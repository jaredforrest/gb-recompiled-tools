#[inline(always)]
unsafe fn apply_and(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0xa0 => gb_and8(ctx, (*ctx).bc.bytes().b),
        0xa1 => gb_and8(ctx, (*ctx).bc.bytes().c),
        0xa2 => gb_and8(ctx, (*ctx).de.bytes().d),
        0xa3 => gb_and8(ctx, (*ctx).de.bytes().e),
        0xa4 => gb_and8(ctx, (*ctx).hl.bytes().h),
        0xa5 => gb_and8(ctx, (*ctx).hl.bytes().l),
        0xa6 => gb_and8(
            ctx,
            interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        ),
        0xa7 => gb_and8(ctx, (*ctx).af.bytes().a),
        0xe6 => gb_and8(ctx, fetch_byte(ctx)),
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn apply_xor(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0xa8 => gb_xor8(ctx, (*ctx).bc.bytes().b),
        0xa9 => gb_xor8(ctx, (*ctx).bc.bytes().c),
        0xaa => gb_xor8(ctx, (*ctx).de.bytes().d),
        0xab => gb_xor8(ctx, (*ctx).de.bytes().e),
        0xac => gb_xor8(ctx, (*ctx).hl.bytes().h),
        0xad => gb_xor8(ctx, (*ctx).hl.bytes().l),
        0xae => gb_xor8(
            ctx,
            interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        ),
        0xaf => gb_xor8(ctx, (*ctx).af.bytes().a),
        0xee => gb_xor8(ctx, fetch_byte(ctx)),
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn apply_or(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0xb0 => gb_or8(ctx, (*ctx).bc.bytes().b),
        0xb1 => gb_or8(ctx, (*ctx).bc.bytes().c),
        0xb2 => gb_or8(ctx, (*ctx).de.bytes().d),
        0xb3 => gb_or8(ctx, (*ctx).de.bytes().e),
        0xb4 => gb_or8(ctx, (*ctx).hl.bytes().h),
        0xb5 => gb_or8(ctx, (*ctx).hl.bytes().l),
        0xb6 => gb_or8(
            ctx,
            interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        ),
        0xb7 => gb_or8(ctx, (*ctx).af.bytes().a),
        0xf6 => gb_or8(ctx, fetch_byte(ctx)),
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn apply_compare(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0xb8 => gb_cp8(ctx, (*ctx).bc.bytes().b),
        0xb9 => gb_cp8(ctx, (*ctx).bc.bytes().c),
        0xba => gb_cp8(ctx, (*ctx).de.bytes().d),
        0xbb => gb_cp8(ctx, (*ctx).de.bytes().e),
        0xbc => gb_cp8(ctx, (*ctx).hl.bytes().h),
        0xbd => gb_cp8(ctx, (*ctx).hl.bytes().l),
        0xbe => gb_cp8(
            ctx,
            interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        ),
        0xbf => gb_cp8(ctx, (*ctx).af.bytes().a),
        0xfe => gb_cp8(ctx, fetch_byte(ctx)),
        _ => unreachable!(),
    }
    Some(cycles)
}
