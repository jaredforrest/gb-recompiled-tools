#[rustfmt::skip]
static OPCODE_CYCLES: [u8; 256] = [
     4, 12,  8,  8,  4,  4,  8,  4, 20,  8,  8,  8,  4,  4,  8,  4, // 00
     4, 12,  8,  8,  4,  4,  8,  4, 12,  8,  8,  8,  4,  4,  8,  4, // 10
     8, 12,  8,  8,  4,  4,  8,  4,  8,  8,  8,  8,  4,  4,  8,  4, // 20
     8, 12,  8,  8, 12, 12, 12,  4,  8,  8,  8,  8,  4,  4,  8,  4, // 30
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4, // 40
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4, // 50
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4, // 60
     8,  8,  8,  8,  8,  8,  4,  8,  4,  4,  4,  4,  4,  4,  8,  4, // 70
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4, // 80
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4, // 90
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4, // A0
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4, // B0
     8, 12, 12, 16, 12, 16,  8, 16,  8, 16, 12,  4, 12, 24,  8, 16, // C0
     8, 12, 12,  4, 12, 16,  8, 16,  8, 16, 12,  4, 12,  4,  8, 16, // D0
    12, 12,  8,  4,  4, 16,  8, 16, 16,  4, 16,  4,  4,  4,  8, 16, // E0
    12, 12,  8,  4,  4, 16,  8, 16, 12,  8, 16,  4,  4,  4,  8, 16, // F0
];
#[rustfmt::skip]
static CB_OPCODE_CYCLES: [u8; 256] = [
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // 00
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // 10
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // 20
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // 30
     8,  8,  8,  8,  8,  8, 12,  8,  8,  8,  8,  8,  8,  8, 12,  8, // 40
     8,  8,  8,  8,  8,  8, 12,  8,  8,  8,  8,  8,  8,  8, 12,  8, // 50
     8,  8,  8,  8,  8,  8, 12,  8,  8,  8,  8,  8,  8,  8, 12,  8, // 60
     8,  8,  8,  8,  8,  8, 12,  8,  8,  8,  8,  8,  8,  8, 12,  8, // 70
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // 80
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // 90
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // A0
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // B0
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // C0
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // D0
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // E0
     8,  8,  8,  8,  8,  8, 16,  8,  8,  8,  8,  8,  8,  8, 16,  8, // F0
];
// PC advances before a bus read. A callback may inspect the new PC.
#[inline(always)]
unsafe fn fetch_byte(ctx: *mut GBContext) -> u8 {
    let address = (*ctx).pc;
    (*ctx).pc = address.wrapping_add(1);
    gb_read8(ctx, address)
}
#[inline(always)]
unsafe fn fetch_word(ctx: *mut GBContext) -> u16 {
    (*ctx).pc = (*ctx).pc.wrapping_add(2);
    gb_read16(ctx, (*ctx).pc.wrapping_sub(2))
}
// Jump and call operands have two separately timed byte reads.
unsafe extern "C" fn interpreter_read_imm16_timed(ctx: *mut GBContext) -> u16 {
    gb_tick(ctx, 7);
    let low: u8 = fetch_byte(ctx);
    gb_tick(ctx, 1);
    gb_tick(ctx, 3);
    let high: u8 = fetch_byte(ctx);
    gb_tick(ctx, 1);
    u16::from_le_bytes([low, high])
}
unsafe extern "C" fn interpreter_final_read8(
    ctx: *mut GBContext,
    addr: u16,
    cycles: &mut u8,
) -> u8 {
    let value = gbrt_timed_bus_read8(ctx, addr, cycles.wrapping_sub(1));
    *cycles = 0;
    value
}
unsafe extern "C" fn interpreter_final_write8(
    ctx: *mut GBContext,
    addr: u16,
    value: u8,
    cycles: &mut u8,
) {
    gbrt_timed_bus_write8(ctx, addr, value, cycles.wrapping_sub(1));
    *cycles = 0;
}
unsafe extern "C" fn get_reg8(ctx: *mut GBContext, idx: u8) -> u8 {
    match idx {
        0 => (*ctx).bc.bytes().b,
        1 => (*ctx).bc.bytes().c,
        2 => (*ctx).de.bytes().d,
        3 => (*ctx).de.bytes().e,
        4 => (*ctx).hl.bytes().h,
        5 => (*ctx).hl.bytes().l,
        6 => gb_read8(ctx, (*ctx).hl.word),
        7 => (*ctx).af.bytes().a,
        _ => 0,
    }
}
unsafe extern "C" fn set_reg8(ctx: *mut GBContext, idx: u8, val: u8) {
    match idx {
        0 => (*ctx).bc.bytes_mut().b = val,
        1 => (*ctx).bc.bytes_mut().c = val,
        2 => (*ctx).de.bytes_mut().d = val,
        3 => (*ctx).de.bytes_mut().e = val,
        4 => (*ctx).hl.bytes_mut().h = val,
        5 => (*ctx).hl.bytes_mut().l = val,
        6 => gb_write8(ctx, (*ctx).hl.word, val),
        7 => (*ctx).af.bytes_mut().a = val,
        _ => {}
    };
}
