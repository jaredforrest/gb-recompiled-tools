#[inline(always)]
unsafe fn step_pair(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x03 => {
            gbrt_timed_inc16(ctx, &raw mut (*ctx).bc.word);
            cycles = 0;
        }
        0x13 => {
            gbrt_timed_inc16(ctx, &raw mut (*ctx).de.word);
            cycles = 0;
        }
        0x23 => {
            gbrt_timed_inc16(ctx, &raw mut (*ctx).hl.word);
            cycles = 0;
        }
        0x33 => {
            gbrt_timed_inc16(ctx, &raw mut (*ctx).sp);
            cycles = 0;
        }
        0x0b => {
            gbrt_timed_dec16(ctx, &raw mut (*ctx).bc.word);
            cycles = 0;
        }
        0x1b => {
            gbrt_timed_dec16(ctx, &raw mut (*ctx).de.word);
            cycles = 0;
        }
        0x2b => {
            gbrt_timed_dec16(ctx, &raw mut (*ctx).hl.word);
            cycles = 0;
        }
        0x3b => {
            gbrt_timed_dec16(ctx, &raw mut (*ctx).sp);
            cycles = 0;
        }
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn word_arithmetic(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x09 => gb_add16(ctx, (*ctx).bc.word),
        0x19 => gb_add16(ctx, (*ctx).de.word),
        0x29 => gb_add16(ctx, (*ctx).hl.word),
        0x39 => gb_add16(ctx, (*ctx).sp),
        0xe8 => {
            let immediate_addr = (*ctx).pc;
            (*ctx).pc = (*ctx).pc.wrapping_add(1);
            gbrt_timed_add_sp(ctx, immediate_addr);
            cycles = 0;
        }
        0xf8 => {
            let immediate_addr = (*ctx).pc;
            (*ctx).pc = (*ctx).pc.wrapping_add(1);
            gbrt_timed_ld_hl_sp_n(ctx, immediate_addr);
            cycles = 0;
        }
        _ => unreachable!(),
    }
    Some(cycles)
}
