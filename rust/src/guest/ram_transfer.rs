unsafe extern "C" fn gbrt_stub_final_read8(ctx: *mut GBContext, addr: u16, cycles: u8) -> u8 {
    return gbrt_timed_bus_read8(ctx, addr, (cycles as u32).wrapping_sub(1) as u8);
}
unsafe extern "C" fn gbrt_stub_final_write8(ctx: *mut GBContext, addr: u16, value: u8, cycles: u8) {
    gbrt_timed_bus_write8(ctx, addr, value, (cycles as u32).wrapping_sub(1) as u8);
}

#[inline(always)]
unsafe fn stub_hl_transfer(ctx: *mut GBContext, addr: u16, opcode: u8) -> u8 {
    match opcode as i32 {
        0x22 => {
            gbrt_timed_hl_write_auto(ctx, (*ctx).af.bytes().a, 1);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0x2a => {
            (*ctx).af.bytes_mut().a = gbrt_timed_hl_read_auto(ctx, 1);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0x32 => {
            gbrt_timed_hl_write_auto(ctx, (*ctx).af.bytes().a, -(1) as i8);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0x3a => {
            (*ctx).af.bytes_mut().a = gbrt_timed_hl_read_auto(ctx, -(1) as i8);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0x77 => {
            gbrt_stub_final_write8(ctx, (*ctx).hl.word, (*ctx).af.bytes().a, 8);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0x7e => {
            (*ctx).af.bytes_mut().a = gbrt_stub_final_read8(ctx, (*ctx).hl.word, 8);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        _ => return 0,
    };
}

#[inline(always)]
unsafe fn stub_io_transfer(ctx: *mut GBContext, addr: u16, opcode: u8) -> u8 {
    match opcode as i32 {
        0xe0 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            let offset: u8 = gb_read8(ctx, (addr as i32 + 1) as u16);
            gbrt_stub_final_write8(
                ctx,
                0xff00u32.wrapping_add(offset as u32) as u16,
                (*ctx).af.bytes().a,
                12,
            );
            (*ctx).pc = (addr as i32 + 2) as u16;
            return 1;
        }
        0xe2 => {
            gbrt_stub_final_write8(
                ctx,
                0xff00u32.wrapping_add((*ctx).bc.bytes().c as u32) as u16,
                (*ctx).af.bytes().a,
                8,
            );
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0xf0 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            let offset: u8 = gb_read8(ctx, (addr as i32 + 1) as u16);
            (*ctx).af.bytes_mut().a =
                gbrt_stub_final_read8(ctx, 0xff00u32.wrapping_add(offset as u32) as u16, 12);
            (*ctx).pc = (addr as i32 + 2) as u16;
            return 1;
        }
        0xf2 => {
            (*ctx).af.bytes_mut().a = gbrt_stub_final_read8(
                ctx,
                0xff00u32.wrapping_add((*ctx).bc.bytes().c as u32) as u16,
                8,
            );
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        _ => return 0,
    };
}

#[inline(always)]
unsafe fn stub_absolute_transfer(ctx: *mut GBContext, addr: u16, opcode: u8) -> u8 {
    if addr >= 0xfffe {
        return 0;
    }
    let target = gb_read16(ctx, addr.wrapping_add(1));
    if opcode == 0xea {
        gbrt_stub_final_write8(ctx, target, (*ctx).af.bytes().a, 16);
    } else {
        (*ctx).af.bytes_mut().a = gbrt_stub_final_read8(ctx, target, 16);
    }
    (*ctx).pc = addr.wrapping_add(3);
    1
}
