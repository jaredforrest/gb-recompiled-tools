#[inline(always)]
unsafe fn load_b(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x40 => {
            if gbrt_test_breakpoint_enabled {
                (*ctx).control.bytes.stopped = 1;
            }
        }
        0x41 => (*ctx).bc.bytes_mut().b = (*ctx).bc.bytes().c,
        0x42 => (*ctx).bc.bytes_mut().b = (*ctx).de.bytes().d,
        0x43 => (*ctx).bc.bytes_mut().b = (*ctx).de.bytes().e,
        0x44 => (*ctx).bc.bytes_mut().b = (*ctx).hl.bytes().h,
        0x45 => (*ctx).bc.bytes_mut().b = (*ctx).hl.bytes().l,
        0x46 => (*ctx).bc.bytes_mut().b = interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        0x47 => (*ctx).bc.bytes_mut().b = (*ctx).af.bytes().a,
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn load_c(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x48 => (*ctx).bc.bytes_mut().c = (*ctx).bc.bytes().b,
        0x49 => {}
        0x4a => (*ctx).bc.bytes_mut().c = (*ctx).de.bytes().d,
        0x4b => (*ctx).bc.bytes_mut().c = (*ctx).de.bytes().e,
        0x4c => (*ctx).bc.bytes_mut().c = (*ctx).hl.bytes().h,
        0x4d => (*ctx).bc.bytes_mut().c = (*ctx).hl.bytes().l,
        0x4e => (*ctx).bc.bytes_mut().c = interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        0x4f => (*ctx).bc.bytes_mut().c = (*ctx).af.bytes().a,
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn load_d(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x50 => (*ctx).de.bytes_mut().d = (*ctx).bc.bytes().b,
        0x51 => (*ctx).de.bytes_mut().d = (*ctx).bc.bytes().c,
        0x52 => {}
        0x53 => (*ctx).de.bytes_mut().d = (*ctx).de.bytes().e,
        0x54 => (*ctx).de.bytes_mut().d = (*ctx).hl.bytes().h,
        0x55 => (*ctx).de.bytes_mut().d = (*ctx).hl.bytes().l,
        0x56 => (*ctx).de.bytes_mut().d = interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        0x57 => (*ctx).de.bytes_mut().d = (*ctx).af.bytes().a,
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn load_e(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x58 => (*ctx).de.bytes_mut().e = (*ctx).bc.bytes().b,
        0x59 => (*ctx).de.bytes_mut().e = (*ctx).bc.bytes().c,
        0x5a => (*ctx).de.bytes_mut().e = (*ctx).de.bytes().d,
        0x5b => {}
        0x5c => (*ctx).de.bytes_mut().e = (*ctx).hl.bytes().h,
        0x5d => (*ctx).de.bytes_mut().e = (*ctx).hl.bytes().l,
        0x5e => (*ctx).de.bytes_mut().e = interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        0x5f => (*ctx).de.bytes_mut().e = (*ctx).af.bytes().a,
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn load_h(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x60 => (*ctx).hl.bytes_mut().h = (*ctx).bc.bytes().b,
        0x61 => (*ctx).hl.bytes_mut().h = (*ctx).bc.bytes().c,
        0x62 => (*ctx).hl.bytes_mut().h = (*ctx).de.bytes().d,
        0x63 => (*ctx).hl.bytes_mut().h = (*ctx).de.bytes().e,
        0x64 => {}
        0x65 => (*ctx).hl.bytes_mut().h = (*ctx).hl.bytes().l,
        0x66 => (*ctx).hl.bytes_mut().h = interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        0x67 => (*ctx).hl.bytes_mut().h = (*ctx).af.bytes().a,
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn load_l(ctx: *mut GBContext, opcode: u8, mut cycles: u8) -> Option<u8> {
    match opcode {
        0x68 => (*ctx).hl.bytes_mut().l = (*ctx).bc.bytes().b,
        0x69 => (*ctx).hl.bytes_mut().l = (*ctx).bc.bytes().c,
        0x6a => (*ctx).hl.bytes_mut().l = (*ctx).de.bytes().d,
        0x6b => (*ctx).hl.bytes_mut().l = (*ctx).de.bytes().e,
        0x6c => (*ctx).hl.bytes_mut().l = (*ctx).hl.bytes().h,
        0x6d => {}
        0x6e => (*ctx).hl.bytes_mut().l = interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
        0x6f => (*ctx).hl.bytes_mut().l = (*ctx).af.bytes().a,
        _ => unreachable!(),
    }
    Some(cycles)
}
// Register loads use direct operands in the Xtensa jump table.

#[inline(always)]
unsafe fn register_load(ctx: *mut GBContext, opcode: u8, cycles: u8) -> Option<u8> {
    match opcode {
        0x40..=0x47 => load_b(ctx, opcode, cycles),
        0x48..=0x4f => load_c(ctx, opcode, cycles),
        0x50..=0x57 => load_d(ctx, opcode, cycles),
        0x58..=0x5f => load_e(ctx, opcode, cycles),
        0x60..=0x67 => load_h(ctx, opcode, cycles),
        0x68..=0x6f => load_l(ctx, opcode, cycles),
        0x70..=0x77 => load_indirect(ctx, opcode, cycles),
        0x78..=0x7f => load_a(ctx, opcode, cycles),
        _ => unreachable!(),
    }
}
