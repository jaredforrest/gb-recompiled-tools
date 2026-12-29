#[inline(always)]
unsafe fn load_word(ctx: *mut GBContext, opcode: u8, cycles: u8) -> Option<u8> {
    match opcode {
        0x08 => {
            let target: u16 = fetch_word(ctx);
            gb_write16(ctx, target, (*ctx).sp);
        }
        0x01 => (*ctx).bc.word = fetch_word(ctx),
        0x11 => (*ctx).de.word = fetch_word(ctx),
        0x21 => (*ctx).hl.word = fetch_word(ctx),
        0x31 => (*ctx).sp = fetch_word(ctx),
        0xf9 => (*ctx).sp = (*ctx).hl.word,
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn stack_op(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0xc5 => {
            gbrt_timed_push16(ctx, (*ctx).bc.word);
            cycles = 0;
        }
        0xd5 => {
            gbrt_timed_push16(ctx, (*ctx).de.word);
            cycles = 0;
        }
        0xe5 => {
            gbrt_timed_push16(ctx, (*ctx).hl.word);
            cycles = 0;
        }
        0xf5 => {
            (*ctx).pack_interpreter_flags();
            gbrt_timed_push16(ctx, (*ctx).af.word & 0xfff0);
            cycles = 0;
        }
        0xc1 => {
            (*ctx).bc.word = gbrt_timed_pop16(ctx);
            cycles = 0;
        }
        0xd1 => {
            (*ctx).de.word = gbrt_timed_pop16(ctx);
            cycles = 0;
        }
        0xe1 => {
            (*ctx).hl.word = gbrt_timed_pop16(ctx);
            cycles = 0;
        }
        0xf1 => {
            let af: u16 = gbrt_timed_pop16(ctx);
            (*ctx).af.word = af & 0xfff0;
            (*ctx).unpack_flags();
            cycles = 0;
        }
        _ => unreachable!(),
    }
    Some(cycles)
}
