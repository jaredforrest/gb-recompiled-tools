// IE is re-sampled after the high stack write. A low write to IF must
// arbitrate using the previous flags. The request can vanish during entry.
const IRQ_FLAGS: usize = 0x0f;
const IRQ_ENABLE: usize = 0x80;
const IRQ_MASK: u8 = 0x1f;

#[no_mangle]
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
pub unsafe extern "C" fn gb_handle_interrupts(ctx: *mut GBContext) {
    if (*ctx).ime == 0 {
        return;
    }
    let flags = *(*ctx).io.add(IRQ_FLAGS);
    let enabled = *(*ctx).io.add(IRQ_ENABLE);
    if flags & enabled & IRQ_MASK == 0 {
        return;
    }

    (*ctx).ime = 0;
    (*ctx).halted = 0;
    (*ctx).stop_mode_active = 0;
    if can_enter_irq(ctx) {
        return enter_irq(ctx, flags & enabled & IRQ_MASK);
    }
    let return_pc = (*ctx).pc;
    gb_tick(ctx, 11);
    (*ctx).sp = (*ctx).sp.wrapping_sub(1);
    gb_write8(ctx, (*ctx).sp, (return_pc >> 8) as u8);
    gb_tick(ctx, 1);
    let mask = *(*ctx).io.add(IRQ_ENABLE) & IRQ_MASK;
    gb_tick(ctx, 3);
    (*ctx).sp = (*ctx).sp.wrapping_sub(1);
    let before = *(*ctx).io.add(IRQ_FLAGS) & IRQ_MASK;
    gb_write8(ctx, (*ctx).sp, return_pc as u8);
    let pending = mask
        & if (*ctx).sp == 0xff0f {
            before
        } else {
            *(*ctx).io.add(IRQ_FLAGS) & IRQ_MASK
        };
    gb_tick(ctx, 1);

    let (vector, bit, name) = match pending.trailing_zeros() {
        0 => (0x40, 1, c"VBLANK"),
        1 => (0x48, 2, c"STAT"),
        2 => (0x50, 4, c"TIMER"),
        3 => (0x58, 8, c"SERIAL"),
        4 => (0x60, 16, c"JOYPAD"),
        _ => (0, 0, c"CANCELLED"),
    };
    gbrt_log_interrupt_service(
        ctx,
        InterruptService {
            name: name.as_ptr(),
            vector,
            if_before: flags,
            ie_reg: enabled,
            interrupt_bit: bit,
            pc_before: return_pc,
            sp_before: (*ctx).sp.wrapping_add(2),
        },
    );
    if bit != 0 {
        *(*ctx).io.add(IRQ_FLAGS) &= !bit;
    }
    gbrt_timed_jump(ctx, vector, 4);
    (*ctx).control.bytes.stopped = 1;
}
#[no_mangle]
pub unsafe extern "C" fn gb_halt(ctx: *mut GBContext) {
    (*ctx).halted = 1;
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_execute_halt(ctx: *mut GBContext, next_pc: u16, cycles: u32) {
    if !ctx.is_null() {
        s3_leave(ctx);
    }
    (*ctx).pc = next_pc;
    if (*ctx).ime == 0 && gb_read8(ctx, 0xffff) & gb_read8(ctx, 0xff0f) & IRQ_MASK != 0 {
        (*ctx).halted = 0;
        (*ctx).halt_bug = 1;
    } else {
        (*ctx).halt_bug = 0;
        gb_halt(ctx);
    }
    gb_tick(ctx, cycles);
}
