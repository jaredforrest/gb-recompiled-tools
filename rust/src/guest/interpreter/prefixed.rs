#[inline(always)]
unsafe fn rotate_operand(ctx: *mut GBContext, bit: u8, val: u8) -> u8 {
    match bit {
        0x00 => gb_rlc(ctx, val),
        0x01 => gb_rrc(ctx, val),
        0x02 => gb_rl(ctx, val),
        0x03 => gb_rr(ctx, val),
        0x04 => gb_sla(ctx, val),
        0x05 => gb_sra(ctx, val),
        0x06 => gb_swap(ctx, val),
        0x07 => gb_srl(ctx, val),
        _ => unreachable!(),
    }
}

#[inline(always)]
unsafe fn prefixed(ctx: *mut GBContext) -> Option<u8> {
    let cb_op = fetch_byte(ctx);
    let mut cycles = CB_OPCODE_CYCLES[cb_op as usize];
    let reg = cb_op & 7;
    let bit = (cb_op >> 3) & 7;
    let memory_operand: bool = reg as i32 == 6;
    let memory_rmw: bool =
        memory_operand as i32 != 0 && !(cb_op as i32 >= 0x40 && (cb_op as i32) < 0x80);
    // Capture HL before the first bus transaction.
    let memory_target: u16 = (*ctx).hl.word;
    let mut val: u8;
    if memory_operand {
        let leading_cycles = if memory_rmw {
            cycles.wrapping_sub(5)
        } else {
            cycles.wrapping_sub(1)
        };
        val = gbrt_timed_bus_read8(ctx, memory_target, leading_cycles);
        if !memory_rmw {
            cycles = 0;
        }
    } else {
        val = get_reg8(ctx, reg);
    }

    // BIT never writes back. All other memory operations use the latched address.
    match cb_op {
        0..=0x3f => val = rotate_operand(ctx, bit, val),
        0x40..=0x7f => {
            gb_bit(ctx, bit, val);
            return Some(cycles);
        }
        0x80..=0xbf => val &= !(1 << bit),
        _ => val |= 1 << bit,
    }
    if memory_rmw {
        gbrt_timed_bus_rmw_write8(ctx, memory_target, val);
        cycles = 0;
    } else {
        set_reg8(ctx, reg, val);
    }
    Some(cycles)
}
