#[inline(always)]
unsafe fn flags_and_stop(ctx: *mut GBContext, opcode: u8, cycles: u8) -> Option<u8> {
    match opcode {
        0x00 => {}
        0x07 => gb_rlca(ctx),
        0x0f => gb_rrca(ctx),
        0x17 => gb_rla(ctx),
        0x1f => gb_rra(ctx),
        0x27 => gb_daa(ctx),
        0x2f => {
            (*ctx).af.bytes_mut().a = !(*ctx).af.bytes().a;
            (*ctx).f_n = 1;
            (*ctx).f_h = 1;
        }
        0x37 => {
            (*ctx).f_n = 0;
            (*ctx).f_h = 0;
            (*ctx).f_c = 1;
        }
        0x3f => {
            (*ctx).f_n = 0;
            (*ctx).f_h = 0;
            (*ctx).f_c = u8::from((*ctx).f_c == 0);
        }
        0x10 => {
            gb_stop(ctx);
            (*ctx).pc = (*ctx).pc.wrapping_add(1);
        }
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn immediate_byte(ctx: *mut GBContext, opcode: u8, cycles: u8) -> Option<u8> {
    match opcode {
        0x06 => (*ctx).bc.bytes_mut().b = fetch_byte(ctx),
        0x0e => (*ctx).bc.bytes_mut().c = fetch_byte(ctx),
        0x16 => (*ctx).de.bytes_mut().d = fetch_byte(ctx),
        0x1e => (*ctx).de.bytes_mut().e = fetch_byte(ctx),
        0x26 => (*ctx).hl.bytes_mut().h = fetch_byte(ctx),
        0x2e => (*ctx).hl.bytes_mut().l = fetch_byte(ctx),
        0x3e => (*ctx).af.bytes_mut().a = fetch_byte(ctx),
        _ => unreachable!(),
    }
    Some(cycles)
}

#[inline(always)]
unsafe fn interrupts_and_unused(ctx: *mut GBContext, opcode: u8, cycles: u8) -> Option<u8> {
    match opcode {
        0xf3 => {
            (*ctx).ime = 0;
            (*ctx).ime_pending = 0;
        }
        0xfb => (*ctx).ime_pending = 1,
        0xd3 | 0xdb | 0xdd | 0xe3 | 0xe4 | 0xeb | 0xec | 0xed | 0xf4 | 0xfc | 0xfd => {
            fprintf(
                stderr,
                b"[GB] Interpreter (0x%04X): Executed unused opcode 0x%02X\n\0" as *const u8
                    as *const ::core::ffi::c_char,
                (*ctx).pc as i32 - 1,
                opcode as i32,
            );
        }
        _ => unreachable!(),
    }
    Some(cycles)
}
