#[inline(always)]
unsafe fn apply_add(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x80 => gb_add8(ctx, (*ctx).bc.bytes().b),
        0x81 => gb_add8(ctx, (*ctx).bc.bytes().c),
        0x82 => gb_add8(ctx, (*ctx).de.bytes().d),
        0x83 => gb_add8(ctx, (*ctx).de.bytes().e),
        0x84 => gb_add8(ctx, (*ctx).hl.bytes().h),
        0x85 => gb_add8(ctx, (*ctx).hl.bytes().l),
        0x86 => gb_add8(
            ctx,
            interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        ),
        0x87 => gb_add8(ctx, (*ctx).af.bytes().a),
        0xc6 => gb_add8(ctx, fetch_byte(ctx)),
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn apply_adc(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x88 => gb_adc8(ctx, (*ctx).bc.bytes().b),
        0x89 => gb_adc8(ctx, (*ctx).bc.bytes().c),
        0x8a => gb_adc8(ctx, (*ctx).de.bytes().d),
        0x8b => gb_adc8(ctx, (*ctx).de.bytes().e),
        0x8c => gb_adc8(ctx, (*ctx).hl.bytes().h),
        0x8d => gb_adc8(ctx, (*ctx).hl.bytes().l),
        0x8e => gb_adc8(
            ctx,
            interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        ),
        0x8f => gb_adc8(ctx, (*ctx).af.bytes().a),
        0xce => gb_adc8(ctx, fetch_byte(ctx)),
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn apply_sub(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x90 => gb_sub8(ctx, (*ctx).bc.bytes().b),
        0x91 => gb_sub8(ctx, (*ctx).bc.bytes().c),
        0x92 => gb_sub8(ctx, (*ctx).de.bytes().d),
        0x93 => gb_sub8(ctx, (*ctx).de.bytes().e),
        0x94 => gb_sub8(ctx, (*ctx).hl.bytes().h),
        0x95 => gb_sub8(ctx, (*ctx).hl.bytes().l),
        0x96 => gb_sub8(
            ctx,
            interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        ),
        0x97 => gb_sub8(ctx, (*ctx).af.bytes().a),
        0xd6 => gb_sub8(ctx, fetch_byte(ctx)),
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn apply_sbc(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x98 => gb_sbc8(ctx, (*ctx).bc.bytes().b),
        0x99 => gb_sbc8(ctx, (*ctx).bc.bytes().c),
        0x9a => gb_sbc8(ctx, (*ctx).de.bytes().d),
        0x9b => gb_sbc8(ctx, (*ctx).de.bytes().e),
        0x9c => gb_sbc8(ctx, (*ctx).hl.bytes().h),
        0x9d => gb_sbc8(ctx, (*ctx).hl.bytes().l),
        0x9e => gb_sbc8(
            ctx,
            interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        ),
        0x9f => gb_sbc8(ctx, (*ctx).af.bytes().a),
        0xde => gb_sbc8(ctx, fetch_byte(ctx)),
        _ => unreachable!(),
    }
    Some(cycles)
}
// ALU helpers update the split flags, including half carry.

#[inline(always)]
unsafe fn accumulator_op(ctx: *mut GBContext, opcode: u8, cycles: u8) -> Option<u8> {
    match opcode {
        0x80 | 0x81 | 0x82 | 0x83 | 0x84 | 0x85 | 0x86 | 0x87 | 0xc6 => {
            apply_add(ctx, opcode, cycles)
        }
        0x88 | 0x89 | 0x8a | 0x8b | 0x8c | 0x8d | 0x8e | 0x8f | 0xce => {
            apply_adc(ctx, opcode, cycles)
        }
        0x90 | 0x91 | 0x92 | 0x93 | 0x94 | 0x95 | 0x96 | 0x97 | 0xd6 => {
            apply_sub(ctx, opcode, cycles)
        }
        0x98 | 0x99 | 0x9a | 0x9b | 0x9c | 0x9d | 0x9e | 0x9f | 0xde => {
            apply_sbc(ctx, opcode, cycles)
        }
        0xa0 | 0xa1 | 0xa2 | 0xa3 | 0xa4 | 0xa5 | 0xa6 | 0xa7 | 0xe6 => {
            apply_and(ctx, opcode, cycles)
        }
        0xa8 | 0xa9 | 0xaa | 0xab | 0xac | 0xad | 0xae | 0xaf | 0xee => {
            apply_xor(ctx, opcode, cycles)
        }
        0xb0 | 0xb1 | 0xb2 | 0xb3 | 0xb4 | 0xb5 | 0xb6 | 0xb7 | 0xf6 => {
            apply_or(ctx, opcode, cycles)
        }
        0xb8 | 0xb9 | 0xba | 0xbb | 0xbc | 0xbd | 0xbe | 0xbf | 0xfe => {
            apply_compare(ctx, opcode, cycles)
        }
        _ => unreachable!(),
    }
}
