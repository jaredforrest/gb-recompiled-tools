// Execution from writable memory. Re-read the instruction on every visit.

unsafe extern "C" fn gbrt_condition_true(ctx: *const GBContext, condition: u8) -> bool {
    match condition as i32 {
        0x00 => return (*ctx).f_z == 0,
        0x01 => return (*ctx).f_z as i32 != 0,
        0x02 => return (*ctx).f_c == 0,
        0x03 => return (*ctx).f_c as i32 != 0,
        _ => return false,
    };
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_try_execute_highmem_stub(ctx: *mut GBContext, addr: u16) -> u8 {
    if ctx.is_null() {
        return 0;
    }
    if (*ctx).dma.active != 0 {
        return 0;
    }
    if (addr as i32) < 0xff00 || addr as i32 >= 0xff80 {
        return 0;
    }
    let opcode: u8 = gb_read8(ctx, addr);

    match opcode {
        0x00 => stub_advance(ctx, addr, 1, 4),
        0xf3 | 0xfb => {
            (*ctx).ime = u8::from(opcode == 0xfb);
            stub_advance(ctx, addr, 1, 4)
        }
        0xc7 | 0xcf | 0xd7 | 0xdf | 0xe7 | 0xef | 0xf7 | 0xff => {
            gbrt_timed_rst(ctx, opcode & 0x38, addr.wrapping_add(1));
            1
        }
        _ => stub_branch(ctx, addr, opcode),
    }
}
include!("ram_dma.rs");
include!("ram_transfer.rs");
include!("ram_arithmetic.rs");

#[inline]
unsafe fn stub_advance(ctx: *mut GBContext, addr: u16, len: u16, ticks: u32) -> u8 {
    // Publish the PC before the final tick, including wrap from high RAM.
    (*ctx).pc = addr.wrapping_add(len);
    gb_tick(ctx, ticks);
    1
}

#[inline(always)]
unsafe fn stub_ram_allowed(ctx: *mut GBContext, addr: u16) -> bool {
    if ctx.is_null() {
        return false;
    }
    let in_wram: bool = addr as i32 >= 0xc000 && (addr as i32) < 0xfe00;
    let in_hram: bool = addr as i32 >= 0xff80 && addr as i32 <= 0xfffe;
    if !in_wram && !in_hram {
        return false;
    }
    if (*ctx).dma.active as i32 != 0 && !in_hram {
        return false;
    }
    true
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_try_execute_ram_stub(ctx: *mut GBContext, addr: u16) -> u8 {
    if !stub_ram_allowed(ctx, addr) {
        return 0;
    }
    let opcode: u8 = gb_read8(ctx, addr);

    match opcode {
        0x00 => stub_advance(ctx, addr, 1, 4),
        0x40 => {
            (*ctx).pc = addr.wrapping_add(1);
            gb_tick(ctx, 4);
            if gbrt_test_breakpoint_enabled {
                (*ctx).control.bytes.stopped = 1;
            }
            1
        }
        0x04 | 0x05 | 0x0c | 0x0d | 0x14 | 0x15 | 0x1c | 0x1d | 0x24 | 0x25 | 0x2c | 0x2d
        | 0x3c | 0x3d => stub_inc_dec(ctx, addr, opcode),
        0x06 | 0x0e | 0x16 | 0x1e | 0x26 | 0x2e | 0x3e => stub_load_immediate(ctx, addr, opcode),
        0x22 | 0x2a | 0x32 | 0x3a | 0x77 | 0x7e => stub_hl_transfer(ctx, addr, opcode),
        0xe0 | 0xe2 | 0xf0 | 0xf2 => stub_io_transfer(ctx, addr, opcode),
        0xea | 0xfa => stub_absolute_transfer(ctx, addr, opcode),
        0xaf | 0xe6 | 0xee | 0xf6 | 0xfe => stub_alu(ctx, addr, opcode),
        0xe8 | 0xf8 => stub_sp_offset(ctx, addr, opcode),
        _ => stub_branch(ctx, addr, opcode),
    }
}

#[inline(always)]
unsafe fn stub_branch(ctx: *mut GBContext, addr: u16, opcode: u8) -> u8 {
    match opcode {
        0x18 | 0x20 | 0x28 | 0x30 | 0x38 => {
            let offset = gb_read8(ctx, addr.wrapping_add(1)) as i8;
            if opcode == 0x18 || gbrt_condition_true(ctx, (opcode >> 3) & 3) {
                (*ctx).pc = (addr as i32 + 2 + offset as i32) as u16;
                gb_tick(ctx, 12);
            } else {
                return stub_advance(ctx, addr, 2, 8);
            }
        }
        0xc0 | 0xc8 | 0xd0 | 0xd8 => {
            if gbrt_condition_true(ctx, (opcode >> 3) & 3) {
                gbrt_timed_ret_cc(ctx);
            } else {
                gbrt_timed_jump(ctx, addr.wrapping_add(1), 8);
            }
        }
        0xc3 | 0xc2 | 0xca | 0xd2 | 0xda => return stub_jump(ctx, addr, opcode),
        0xcd | 0xc4 | 0xcc | 0xd4 | 0xdc => return stub_call(ctx, addr, opcode),
        0xc9 => gbrt_timed_ret(ctx),
        0xd9 => gbrt_timed_reti(ctx),
        0xe9 => gbrt_timed_jump(ctx, (*ctx).hl.word, 4),
        _ => return 0,
    }
    1
}

#[inline(always)]
unsafe fn stub_jump(ctx: *mut GBContext, addr: u16, opcode: u8) -> u8 {
    // Only the unconditional JP permits the immediate operand to wrap.
    if opcode != 0xc3 && addr >= 0xfffe {
        return 0;
    }
    let target = gb_read16(ctx, addr.wrapping_add(1));
    if opcode == 0xc3 || gbrt_condition_true(ctx, (opcode >> 3) & 3) {
        gbrt_timed_jump(ctx, target, 16);
    } else {
        gbrt_timed_jump(ctx, addr.wrapping_add(3), 12);
    }
    1
}

#[inline(always)]
unsafe fn stub_call(ctx: *mut GBContext, addr: u16, opcode: u8) -> u8 {
    if addr >= 0xfffd {
        return 0;
    }
    let target = gb_read16(ctx, addr.wrapping_add(1));
    let next = addr.wrapping_add(3);
    if opcode == 0xcd || gbrt_condition_true(ctx, (opcode >> 3) & 3) {
        gbrt_timed_call(ctx, target, next);
    } else {
        gbrt_timed_jump(ctx, next, 12);
    }
    1
}
