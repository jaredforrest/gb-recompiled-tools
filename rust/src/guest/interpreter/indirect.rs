#[inline(always)]
unsafe fn load_indirect(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x70 => interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).bc.bytes().b, &mut cycles),
        0x71 => interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).bc.bytes().c, &mut cycles),
        0x72 => interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).de.bytes().d, &mut cycles),
        0x73 => interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).de.bytes().e, &mut cycles),
        0x74 => interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).hl.bytes().h, &mut cycles),
        0x75 => interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).hl.bytes().l, &mut cycles),
        0x76 => {
            gbrt_execute_halt(ctx, (*ctx).pc, cycles as u32);
            return None;
        }
        0x77 => interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).af.bytes().a, &mut cycles),
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn load_a(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x78 => (*ctx).af.bytes_mut().a = (*ctx).bc.bytes().b,
        0x79 => (*ctx).af.bytes_mut().a = (*ctx).bc.bytes().c,
        0x7a => (*ctx).af.bytes_mut().a = (*ctx).de.bytes().d,
        0x7b => (*ctx).af.bytes_mut().a = (*ctx).de.bytes().e,
        0x7c => (*ctx).af.bytes_mut().a = (*ctx).hl.bytes().h,
        0x7d => (*ctx).af.bytes_mut().a = (*ctx).hl.bytes().l,
        0x7e => (*ctx).af.bytes_mut().a = interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        0x7f => {}
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn addressed_load(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0xea => {
            let target: u16 = fetch_word(ctx);
            interpreter_final_write8(ctx, target, (*ctx).af.bytes().a, &mut cycles);
        }
        0xfa => {
            let target: u16 = fetch_word(ctx);
            (*ctx).af.bytes_mut().a = interpreter_final_read8(ctx, target, &mut cycles);
        }
        0xe0 => {
            let target: u16 = 0xff00 | u16::from(fetch_byte(ctx));
            interpreter_final_write8(ctx, target, (*ctx).af.bytes().a, &mut cycles);
        }
        0xf0 => {
            let target: u16 = 0xff00 | u16::from(fetch_byte(ctx));
            (*ctx).af.bytes_mut().a = interpreter_final_read8(ctx, target, &mut cycles);
        }
        0xe2 => interpreter_final_write8(
            ctx,
            0xff00 | u16::from((*ctx).bc.bytes().c),
            (*ctx).af.bytes().a,
            &mut cycles,
        ),
        0xf2 => {
            (*ctx).af.bytes_mut().a =
                interpreter_final_read8(ctx, 0xff00 | u16::from((*ctx).bc.bytes().c), &mut cycles)
        }
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn pair_load(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x0a => (*ctx).af.bytes_mut().a = interpreter_final_read8(ctx, (*ctx).bc.word, &mut cycles),
        0x1a => (*ctx).af.bytes_mut().a = interpreter_final_read8(ctx, (*ctx).de.word, &mut cycles),
        0x02 => interpreter_final_write8(ctx, (*ctx).bc.word, (*ctx).af.bytes().a, &mut cycles),
        0x12 => interpreter_final_write8(ctx, (*ctx).de.word, (*ctx).af.bytes().a, &mut cycles),
        0x22 => {
            gbrt_timed_hl_write_auto(ctx, (*ctx).af.bytes().a, 1);
            cycles = 0;
        }
        0x2a => {
            (*ctx).af.bytes_mut().a = gbrt_timed_hl_read_auto(ctx, 1);
            cycles = 0;
        }
        0x32 => {
            gbrt_timed_hl_write_auto(ctx, (*ctx).af.bytes().a, -1);
            cycles = 0;
        }
        0x3a => {
            (*ctx).af.bytes_mut().a = gbrt_timed_hl_read_auto(ctx, -1);
            cycles = 0;
        }
        _ => unreachable!(),
    }
    Some(cycles)
}
