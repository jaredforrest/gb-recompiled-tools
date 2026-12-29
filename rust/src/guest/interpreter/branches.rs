// Taken transfers end the session and return to native dispatch.

#[inline(always)]
unsafe fn branch_taken(ctx: *mut GBContext, opcode: u8) -> bool {
    match (opcode >> 3) & 3 {
        0 => (*ctx).f_z == 0,
        1 => (*ctx).f_z != 0,
        2 => (*ctx).f_c == 0,
        _ => (*ctx).f_c != 0,
    }
}

#[inline(always)]
unsafe fn trace_destination(ctx: *mut GBContext, target: u16) {
    gbrt_log_trace(
        ctx,
        if target < 0x4000 { 0 } else { (*ctx).rom_bank },
        target,
    );
}

#[inline(always)]
unsafe fn absolute_transfer(ctx: *mut GBContext, opcode: u8) -> Option<u8> {
    let dest = interpreter_read_imm16_timed(ctx);
    // The operand fetch can call back into hardware and change the flags.
    if !matches!(opcode, 0xc3 | 0xcd) && !branch_taken(ctx, opcode) {
        return Some(0);
    }
    trace_destination(ctx, dest);
    if opcode == 0xcd || opcode & 7 == 4 {
        gbrt_timed_call_after_imm16(ctx, dest, (*ctx).pc);
    } else {
        gbrt_timed_jump(ctx, dest, 4);
    }
    None
}

#[inline(always)]
unsafe fn relative_transfer(ctx: *mut GBContext, opcode: u8, cycles: u8) -> Option<u8> {
    let off = fetch_byte(ctx) as i8;
    if opcode != 0x18 && !branch_taken(ctx, opcode) {
        return Some(cycles);
    }
    let dest = (*ctx).pc.wrapping_add_signed(i16::from(off));
    trace_destination(ctx, dest);
    (*ctx).pc = dest;
    gb_tick(ctx, u32::from(cycles) + if opcode == 0x18 { 0 } else { 4 });
    None
}

#[inline(always)]
unsafe fn transfer_control(ctx: *mut GBContext, opcode: u8, cycles: u8) -> Option<u8> {
    match opcode {
        0xe9 => {
            trace_destination(ctx, (*ctx).hl.word);
            gbrt_timed_jump(ctx, (*ctx).hl.word, cycles);
        }
        0xc9 => gbrt_timed_ret(ctx),
        0xd9 => gbrt_timed_reti(ctx),
        0xc0 | 0xc8 | 0xd0 | 0xd8 => {
            if !branch_taken(ctx, opcode) {
                return Some(cycles);
            }
            gbrt_timed_ret_cc(ctx);
        }
        0xc7 | 0xcf | 0xd7 | 0xdf | 0xe7 | 0xef | 0xf7 | 0xff => {
            gbrt_timed_rst(ctx, opcode & 0x38, (*ctx).pc)
        }
        0x18 | 0x20 | 0x28 | 0x30 | 0x38 => return relative_transfer(ctx, opcode, cycles),
        _ => return absolute_transfer(ctx, opcode),
    }
    None
}
