//! Single-step and fallback execution for the LR35902.
//! Bus and tick calls can re-enter the runtime. Never hold a register
//! borrow across a call that can execute guest hardware.
use super::state::*;
extern "C" {
    static mut gbrt_trace_enabled: bool;
    static mut gbrt_test_breakpoint_enabled: bool;
    static mut gbrt_instruction_count: u64;
    static mut gbrt_instruction_limit: u64;
    static mut gbrt_instruction_limit_callback: Option<unsafe extern "C" fn() -> ()>;
    fn gb_read8(ctx: *mut GBContext, addr: u16) -> u8;
    fn gb_resolve_rom_bank(ctx: *const GBContext, addr: u16) -> u16;
    fn gb_write8(ctx: *mut GBContext, addr: u16, value: u8);
    fn gb_read16(ctx: *mut GBContext, addr: u16) -> u16;
    fn gb_write16(ctx: *mut GBContext, addr: u16, value: u16);
    fn gbrt_timed_push16(ctx: *mut GBContext, value: u16);
    fn gbrt_timed_pop16(ctx: *mut GBContext) -> u16;
    fn gb_add8(ctx: *mut GBContext, value: u8);
    fn gb_adc8(ctx: *mut GBContext, value: u8);
    fn gb_sub8(ctx: *mut GBContext, value: u8);
    fn gb_sbc8(ctx: *mut GBContext, value: u8);
    fn gb_and8(ctx: *mut GBContext, value: u8);
    fn gb_or8(ctx: *mut GBContext, value: u8);
    fn gb_xor8(ctx: *mut GBContext, value: u8);
    fn gb_cp8(ctx: *mut GBContext, value: u8);
    fn gb_inc8(ctx: *mut GBContext, value: u8) -> u8;
    fn gb_dec8(ctx: *mut GBContext, value: u8) -> u8;
    fn gb_add16(ctx: *mut GBContext, value: u16);
    fn gbrt_timed_inc16(ctx: *mut GBContext, value: *mut u16);
    fn gbrt_timed_dec16(ctx: *mut GBContext, value: *mut u16);
    fn gbrt_timed_hl_read_auto(ctx: *mut GBContext, delta: i8) -> u8;
    fn gbrt_timed_hl_write_auto(ctx: *mut GBContext, value: u8, delta: i8);
    fn gbrt_timed_add_sp(ctx: *mut GBContext, immediate_addr: u16);
    fn gbrt_timed_ld_hl_sp_n(ctx: *mut GBContext, immediate_addr: u16);
    fn gb_rlc(ctx: *mut GBContext, value: u8) -> u8;
    fn gb_rrc(ctx: *mut GBContext, value: u8) -> u8;
    fn gb_rl(ctx: *mut GBContext, value: u8) -> u8;
    fn gb_rr(ctx: *mut GBContext, value: u8) -> u8;
    fn gb_sla(ctx: *mut GBContext, value: u8) -> u8;
    fn gb_sra(ctx: *mut GBContext, value: u8) -> u8;
    fn gb_srl(ctx: *mut GBContext, value: u8) -> u8;
    fn gb_swap(ctx: *mut GBContext, value: u8) -> u8;
    fn gb_rlca(ctx: *mut GBContext);
    fn gb_rrca(ctx: *mut GBContext);
    fn gb_rla(ctx: *mut GBContext);
    fn gb_rra(ctx: *mut GBContext);
    fn gb_bit(ctx: *mut GBContext, bit: u8, value: u8);
    fn gb_daa(ctx: *mut GBContext);
    fn gbrt_timed_call_after_imm16(ctx: *mut GBContext, target: u16, return_address: u16);
    fn gbrt_timed_ret(ctx: *mut GBContext);
    fn gbrt_timed_ret_cc(ctx: *mut GBContext);
    fn gbrt_timed_reti(ctx: *mut GBContext);
    fn gbrt_timed_rst(ctx: *mut GBContext, vector: u8, return_address: u16);
    fn gbrt_timed_jump(ctx: *mut GBContext, target: u16, instruction_cycles: u8);
    fn gbrt_try_execute_hram_stub(ctx: *mut GBContext, addr: u16) -> u8;
    fn gbrt_try_execute_highmem_stub(ctx: *mut GBContext, addr: u16) -> u8;
    fn gbrt_try_execute_ram_stub(ctx: *mut GBContext, addr: u16) -> u8;
    fn gbrt_execute_halt(ctx: *mut GBContext, next_pc: u16, cycles: u32);
    fn gb_stop(ctx: *mut GBContext);
    fn gb_tick(ctx: *mut GBContext, cycles: u32);
    fn gbrt_note_interpreter_session(
        ctx: *mut GBContext,
        bank: u16,
        addr: u16,
        instructions: u32,
        cycles: u32,
    );
    fn gbrt_log_trace(ctx: *mut GBContext, bank: u16, addr: u16);
    #[cfg_attr(target_arch = "xtensa", link_name = "ink_stderr")]
    static mut stderr: *mut ::core::ffi::c_void;
    fn exit(_: i32) -> !;
    fn fprintf(_: *mut ::core::ffi::c_void, _: *const ::core::ffi::c_char, ...) -> i32;
}
include!("timed_bus.rs");
#[inline]
unsafe extern "C" fn gbrt_timed_bus_rmw_write8(ctx: *mut GBContext, addr: u16, value: u8) {
    gb_write8(ctx, addr, value);
    gb_tick(ctx, 4);
}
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
unsafe extern "C" fn gbrt_finish_interpreter_session(
    ctx: *mut GBContext,
    entry_bank: u16,
    entry_addr: u16,
    instructions_executed: u32,
    entry_cycles: u32,
) {
    if ctx.is_null() {
        return;
    }
    gbrt_note_interpreter_session(
        ctx,
        entry_bank,
        entry_addr,
        instructions_executed,
        (*ctx).cycles.wrapping_sub(entry_cycles),
    );
}
/// Execute until a control transfer, stop or single-step boundary.
///
/// # Safety
/// The caller owns a live context and mapped bus for the entire session.
/// Only the emulation core may update the interpreter counters.
#[no_mangle]
pub unsafe extern "C" fn gb_interpret(ctx: *mut GBContext, addr: u16) {
    (*ctx).pc = addr;
    let entry_bank: u16 = gb_resolve_rom_bank(ctx, addr);
    let entry_cycles: u32 = (*ctx).cycles;
    gbrt_log_trace(ctx, gb_resolve_rom_bank(ctx, addr), addr);
    let mut instructions_executed: u32 = 0;
    macro_rules! finish {
        () => {{
            gbrt_finish_interpreter_session(
                ctx,
                entry_bank,
                addr,
                instructions_executed,
                entry_cycles,
            );
            return;
        }};
    }
    macro_rules! trace_target {
        ($target:expr) => {
            gbrt_log_trace(
                ctx,
                if $target < 0x4000 { 0 } else { (*ctx).rom_bank },
                $target,
            )
        };
    }
    while (*ctx).control.bytes.stopped == 0 {
        instructions_executed = instructions_executed.wrapping_add(1);
        if gbrt_instruction_limit > 0 && gbrt_instruction_count >= gbrt_instruction_limit {
            fprintf(
                stderr,
                b"[LIMIT] Reached instruction limit %llu\n\0" as *const u8
                    as *const ::core::ffi::c_char,
                gbrt_instruction_limit as ::core::ffi::c_ulonglong,
            );
            if let Some(callback) = gbrt_instruction_limit_callback {
                callback();
            }
            exit(0);
        }
        gbrt_instruction_count = gbrt_instruction_count.wrapping_add(1);
        if gbrt_trace_enabled {
            fprintf(
                stderr,
                b"[GB] Interpreter (0x%04X): Regs A=%02X B=%02X C=%02X D=%02X E=%02X H=%02X L=%02X SP=%04X HL=%04X\n\0"
                    as *const u8 as *const ::core::ffi::c_char,
                (*ctx).pc as i32,
                (*ctx).af.bytes().a as i32,
                (*ctx).bc.bytes().b as i32,
                (*ctx).bc.bytes().c as i32,
                (*ctx).de.bytes().d as i32,
                (*ctx).de.bytes().e as i32,
                (*ctx).hl.bytes().h as i32,
                (*ctx).hl.bytes().l as i32,
                (*ctx).sp as i32,
                (*ctx).hl.word as i32,
            );
        }
        if (*ctx).halt_bug == 0
            && ((*ctx).pc as i32 >= 0xff00
                && ((*ctx).pc as i32) < 0xff80
                && gbrt_try_execute_highmem_stub(ctx, (*ctx).pc) as i32 != 0
                || (*ctx).pc as i32 >= 0xff80
                    && (*ctx).pc as i32 <= 0xfffe
                    && gbrt_try_execute_hram_stub(ctx, (*ctx).pc) as i32 != 0
                || (*ctx).pc as i32 >= 0xc000
                    && ((*ctx).pc as i32) < 0xffff
                    && gbrt_try_execute_ram_stub(ctx, (*ctx).pc) as i32 != 0)
        {
            if (*ctx).control.bytes.single_step_mode != 0 {
                finish!();
            }
        } else {
            // INTERPRETER_FETCH_HOOK
            // The HALT bug suppresses just this fetch's increment.
            let opcode = if (*ctx).halt_bug != 0 {
                let byte = gb_read8(ctx, (*ctx).pc);
                (*ctx).halt_bug = 0;
                byte
            } else {
                fetch_byte(ctx)
            };
            let mut cycles: u8 = OPCODE_CYCLES[usize::from(opcode)];

            // Expand branches at the opcode site. A flag test must happen
            // after the operand fetch and its possible hardware callbacks.
            macro_rules! jump_if {
                ($condition:expr) => {{
                    let dest: u16 = interpreter_read_imm16_timed(ctx);
                    if $condition {
                        trace_target!(dest);
                        gbrt_timed_jump(ctx, dest, 4);
                        finish!();
                    }
                    cycles = 0;
                }};
            }
            macro_rules! relative_if {
                ($condition:expr) => {{
                    let off: i8 = fetch_byte(ctx) as i8;
                    if $condition {
                        let dest: u16 = (*ctx).pc.wrapping_add_signed(i16::from(off));
                        trace_target!(dest);
                        (*ctx).pc = dest;
                        gb_tick(ctx, u32::from(cycles) + 4);
                        finish!();
                    }
                }};
            }
            macro_rules! call_if {
                ($condition:expr) => {{
                    let dest: u16 = interpreter_read_imm16_timed(ctx);
                    if $condition {
                        trace_target!(dest);
                        gbrt_timed_call_after_imm16(ctx, dest, (*ctx).pc);
                        finish!();
                    }
                    cycles = 0;
                }};
            }
            macro_rules! return_if {
                ($condition:expr) => {{
                    if $condition {
                        gbrt_timed_ret_cc(ctx);
                        finish!();
                    }
                }};
            }
            macro_rules! restart {
                ($vector:expr) => {{
                    gbrt_timed_rst(ctx, $vector, (*ctx).pc);
                    finish!();
                }};
            }
            // A timed helper consumes its own cycles. Only the remainder
            // reaches the final tick. Keep this match exhaustive.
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
                0x06 => (*ctx).bc.bytes_mut().b = fetch_byte(ctx),
                0x0e => (*ctx).bc.bytes_mut().c = fetch_byte(ctx),
                0x16 => (*ctx).de.bytes_mut().d = fetch_byte(ctx),
                0x1e => (*ctx).de.bytes_mut().e = fetch_byte(ctx),
                0x26 => (*ctx).hl.bytes_mut().h = fetch_byte(ctx),
                0x2e => (*ctx).hl.bytes_mut().l = fetch_byte(ctx),
                0x3e => (*ctx).af.bytes_mut().a = fetch_byte(ctx),
                // Register loads use direct operands in the Xtensa jump table.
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
                0x46 => {
                    (*ctx).bc.bytes_mut().b =
                        interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles)
                }
                0x47 => (*ctx).bc.bytes_mut().b = (*ctx).af.bytes().a,
                0x48 => (*ctx).bc.bytes_mut().c = (*ctx).bc.bytes().b,
                0x49 => {}
                0x4a => (*ctx).bc.bytes_mut().c = (*ctx).de.bytes().d,
                0x4b => (*ctx).bc.bytes_mut().c = (*ctx).de.bytes().e,
                0x4c => (*ctx).bc.bytes_mut().c = (*ctx).hl.bytes().h,
                0x4d => (*ctx).bc.bytes_mut().c = (*ctx).hl.bytes().l,
                0x4e => {
                    (*ctx).bc.bytes_mut().c =
                        interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles)
                }
                0x4f => (*ctx).bc.bytes_mut().c = (*ctx).af.bytes().a,
                0x50 => (*ctx).de.bytes_mut().d = (*ctx).bc.bytes().b,
                0x51 => (*ctx).de.bytes_mut().d = (*ctx).bc.bytes().c,
                0x52 => {}
                0x53 => (*ctx).de.bytes_mut().d = (*ctx).de.bytes().e,
                0x54 => (*ctx).de.bytes_mut().d = (*ctx).hl.bytes().h,
                0x55 => (*ctx).de.bytes_mut().d = (*ctx).hl.bytes().l,
                0x56 => {
                    (*ctx).de.bytes_mut().d =
                        interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles)
                }
                0x57 => (*ctx).de.bytes_mut().d = (*ctx).af.bytes().a,
                0x58 => (*ctx).de.bytes_mut().e = (*ctx).bc.bytes().b,
                0x59 => (*ctx).de.bytes_mut().e = (*ctx).bc.bytes().c,
                0x5a => (*ctx).de.bytes_mut().e = (*ctx).de.bytes().d,
                0x5b => {}
                0x5c => (*ctx).de.bytes_mut().e = (*ctx).hl.bytes().h,
                0x5d => (*ctx).de.bytes_mut().e = (*ctx).hl.bytes().l,
                0x5e => {
                    (*ctx).de.bytes_mut().e =
                        interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles)
                }
                0x5f => (*ctx).de.bytes_mut().e = (*ctx).af.bytes().a,
                0x60 => (*ctx).hl.bytes_mut().h = (*ctx).bc.bytes().b,
                0x61 => (*ctx).hl.bytes_mut().h = (*ctx).bc.bytes().c,
                0x62 => (*ctx).hl.bytes_mut().h = (*ctx).de.bytes().d,
                0x63 => (*ctx).hl.bytes_mut().h = (*ctx).de.bytes().e,
                0x64 => {}
                0x65 => (*ctx).hl.bytes_mut().h = (*ctx).hl.bytes().l,
                0x66 => {
                    (*ctx).hl.bytes_mut().h =
                        interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles)
                }
                0x67 => (*ctx).hl.bytes_mut().h = (*ctx).af.bytes().a,
                0x68 => (*ctx).hl.bytes_mut().l = (*ctx).bc.bytes().b,
                0x69 => (*ctx).hl.bytes_mut().l = (*ctx).bc.bytes().c,
                0x6a => (*ctx).hl.bytes_mut().l = (*ctx).de.bytes().d,
                0x6b => (*ctx).hl.bytes_mut().l = (*ctx).de.bytes().e,
                0x6c => (*ctx).hl.bytes_mut().l = (*ctx).hl.bytes().h,
                0x6d => {}
                0x6e => {
                    (*ctx).hl.bytes_mut().l =
                        interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles)
                }
                0x6f => (*ctx).hl.bytes_mut().l = (*ctx).af.bytes().a,
                0x70 => {
                    interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).bc.bytes().b, &mut cycles)
                }
                0x71 => {
                    interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).bc.bytes().c, &mut cycles)
                }
                0x72 => {
                    interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).de.bytes().d, &mut cycles)
                }
                0x73 => {
                    interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).de.bytes().e, &mut cycles)
                }
                0x74 => {
                    interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).hl.bytes().h, &mut cycles)
                }
                0x75 => {
                    interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).hl.bytes().l, &mut cycles)
                }
                0x76 => {
                    gbrt_execute_halt(ctx, (*ctx).pc, cycles as u32);
                    finish!();
                }
                0x77 => {
                    interpreter_final_write8(ctx, (*ctx).hl.word, (*ctx).af.bytes().a, &mut cycles)
                }
                0x78 => (*ctx).af.bytes_mut().a = (*ctx).bc.bytes().b,
                0x79 => (*ctx).af.bytes_mut().a = (*ctx).bc.bytes().c,
                0x7a => (*ctx).af.bytes_mut().a = (*ctx).de.bytes().d,
                0x7b => (*ctx).af.bytes_mut().a = (*ctx).de.bytes().e,
                0x7c => (*ctx).af.bytes_mut().a = (*ctx).hl.bytes().h,
                0x7d => (*ctx).af.bytes_mut().a = (*ctx).hl.bytes().l,
                0x7e => {
                    (*ctx).af.bytes_mut().a =
                        interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles)
                }
                0x7f => {}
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
                    (*ctx).af.bytes_mut().a = interpreter_final_read8(
                        ctx,
                        0xff00 | u16::from((*ctx).bc.bytes().c),
                        &mut cycles,
                    )
                }
                0x0a => {
                    (*ctx).af.bytes_mut().a =
                        interpreter_final_read8(ctx, (*ctx).bc.word, &mut cycles)
                }
                0x1a => {
                    (*ctx).af.bytes_mut().a =
                        interpreter_final_read8(ctx, (*ctx).de.word, &mut cycles)
                }
                0x02 => {
                    interpreter_final_write8(ctx, (*ctx).bc.word, (*ctx).af.bytes().a, &mut cycles)
                }
                0x12 => {
                    interpreter_final_write8(ctx, (*ctx).de.word, (*ctx).af.bytes().a, &mut cycles)
                }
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
                0x08 => {
                    let target: u16 = fetch_word(ctx);
                    gb_write16(ctx, target, (*ctx).sp);
                }
                0x01 => (*ctx).bc.word = fetch_word(ctx),
                0x11 => (*ctx).de.word = fetch_word(ctx),
                0x21 => (*ctx).hl.word = fetch_word(ctx),
                0x31 => (*ctx).sp = fetch_word(ctx),
                0xf9 => (*ctx).sp = (*ctx).hl.word,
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
                0x04 => (*ctx).bc.bytes_mut().b = gb_inc8(ctx, (*ctx).bc.bytes().b),
                0x05 => (*ctx).bc.bytes_mut().b = gb_dec8(ctx, (*ctx).bc.bytes().b),
                0x0c => (*ctx).bc.bytes_mut().c = gb_inc8(ctx, (*ctx).bc.bytes().c),
                0x0d => (*ctx).bc.bytes_mut().c = gb_dec8(ctx, (*ctx).bc.bytes().c),
                0x14 => (*ctx).de.bytes_mut().d = gb_inc8(ctx, (*ctx).de.bytes().d),
                0x15 => (*ctx).de.bytes_mut().d = gb_dec8(ctx, (*ctx).de.bytes().d),
                0x1c => (*ctx).de.bytes_mut().e = gb_inc8(ctx, (*ctx).de.bytes().e),
                0x1d => (*ctx).de.bytes_mut().e = gb_dec8(ctx, (*ctx).de.bytes().e),
                0x24 => (*ctx).hl.bytes_mut().h = gb_inc8(ctx, (*ctx).hl.bytes().h),
                0x25 => (*ctx).hl.bytes_mut().h = gb_dec8(ctx, (*ctx).hl.bytes().h),
                0x2c => (*ctx).hl.bytes_mut().l = gb_inc8(ctx, (*ctx).hl.bytes().l),
                0x2d => (*ctx).hl.bytes_mut().l = gb_dec8(ctx, (*ctx).hl.bytes().l),
                0x3c => (*ctx).af.bytes_mut().a = gb_inc8(ctx, (*ctx).af.bytes().a),
                0x3d => (*ctx).af.bytes_mut().a = gb_dec8(ctx, (*ctx).af.bytes().a),
                0x34 => {
                    let target: u16 = (*ctx).hl.word;
                    let mut value: u8 = gbrt_timed_bus_read8(ctx, target, cycles.wrapping_sub(5));
                    value = gb_inc8(ctx, value);
                    gbrt_timed_bus_rmw_write8(ctx, target, value);
                    cycles = 0;
                }
                0x35 => {
                    let target: u16 = (*ctx).hl.word;
                    let mut value: u8 = gbrt_timed_bus_read8(ctx, target, cycles.wrapping_sub(5));
                    value = gb_dec8(ctx, value);
                    gbrt_timed_bus_rmw_write8(ctx, target, value);
                    cycles = 0;
                }
                0x36 => {
                    let value: u8 = fetch_byte(ctx);
                    interpreter_final_write8(ctx, (*ctx).hl.word, value, &mut cycles);
                }
                // ALU helpers update the split flags, including half carry.
                0x80 => gb_add8(ctx, (*ctx).bc.bytes().b),
                0x81 => gb_add8(ctx, (*ctx).bc.bytes().c),
                0x82 => gb_add8(ctx, (*ctx).de.bytes().d),
                0x83 => gb_add8(ctx, (*ctx).de.bytes().e),
                0x84 => gb_add8(ctx, (*ctx).hl.bytes().h),
                0x85 => gb_add8(ctx, (*ctx).hl.bytes().l),
                0x86 => gb_add8(
                    ctx,
                    interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
                ),
                0x87 => gb_add8(ctx, (*ctx).af.bytes().a),
                0xc6 => gb_add8(ctx, fetch_byte(ctx)),
                0x88 => gb_adc8(ctx, (*ctx).bc.bytes().b),
                0x89 => gb_adc8(ctx, (*ctx).bc.bytes().c),
                0x8a => gb_adc8(ctx, (*ctx).de.bytes().d),
                0x8b => gb_adc8(ctx, (*ctx).de.bytes().e),
                0x8c => gb_adc8(ctx, (*ctx).hl.bytes().h),
                0x8d => gb_adc8(ctx, (*ctx).hl.bytes().l),
                0x8e => gb_adc8(
                    ctx,
                    interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
                ),
                0x8f => gb_adc8(ctx, (*ctx).af.bytes().a),
                0xce => gb_adc8(ctx, fetch_byte(ctx)),
                0x90 => gb_sub8(ctx, (*ctx).bc.bytes().b),
                0x91 => gb_sub8(ctx, (*ctx).bc.bytes().c),
                0x92 => gb_sub8(ctx, (*ctx).de.bytes().d),
                0x93 => gb_sub8(ctx, (*ctx).de.bytes().e),
                0x94 => gb_sub8(ctx, (*ctx).hl.bytes().h),
                0x95 => gb_sub8(ctx, (*ctx).hl.bytes().l),
                0x96 => gb_sub8(
                    ctx,
                    interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
                ),
                0x97 => gb_sub8(ctx, (*ctx).af.bytes().a),
                0xd6 => gb_sub8(ctx, fetch_byte(ctx)),
                0x98 => gb_sbc8(ctx, (*ctx).bc.bytes().b),
                0x99 => gb_sbc8(ctx, (*ctx).bc.bytes().c),
                0x9a => gb_sbc8(ctx, (*ctx).de.bytes().d),
                0x9b => gb_sbc8(ctx, (*ctx).de.bytes().e),
                0x9c => gb_sbc8(ctx, (*ctx).hl.bytes().h),
                0x9d => gb_sbc8(ctx, (*ctx).hl.bytes().l),
                0x9e => gb_sbc8(
                    ctx,
                    interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
                ),
                0x9f => gb_sbc8(ctx, (*ctx).af.bytes().a),
                0xde => gb_sbc8(ctx, fetch_byte(ctx)),
                0xa0 => gb_and8(ctx, (*ctx).bc.bytes().b),
                0xa1 => gb_and8(ctx, (*ctx).bc.bytes().c),
                0xa2 => gb_and8(ctx, (*ctx).de.bytes().d),
                0xa3 => gb_and8(ctx, (*ctx).de.bytes().e),
                0xa4 => gb_and8(ctx, (*ctx).hl.bytes().h),
                0xa5 => gb_and8(ctx, (*ctx).hl.bytes().l),
                0xa6 => gb_and8(
                    ctx,
                    interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
                ),
                0xa7 => gb_and8(ctx, (*ctx).af.bytes().a),
                0xe6 => gb_and8(ctx, fetch_byte(ctx)),
                0xa8 => gb_xor8(ctx, (*ctx).bc.bytes().b),
                0xa9 => gb_xor8(ctx, (*ctx).bc.bytes().c),
                0xaa => gb_xor8(ctx, (*ctx).de.bytes().d),
                0xab => gb_xor8(ctx, (*ctx).de.bytes().e),
                0xac => gb_xor8(ctx, (*ctx).hl.bytes().h),
                0xad => gb_xor8(ctx, (*ctx).hl.bytes().l),
                0xae => gb_xor8(
                    ctx,
                    interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
                ),
                0xaf => gb_xor8(ctx, (*ctx).af.bytes().a),
                0xee => gb_xor8(ctx, fetch_byte(ctx)),
                0xb0 => gb_or8(ctx, (*ctx).bc.bytes().b),
                0xb1 => gb_or8(ctx, (*ctx).bc.bytes().c),
                0xb2 => gb_or8(ctx, (*ctx).de.bytes().d),
                0xb3 => gb_or8(ctx, (*ctx).de.bytes().e),
                0xb4 => gb_or8(ctx, (*ctx).hl.bytes().h),
                0xb5 => gb_or8(ctx, (*ctx).hl.bytes().l),
                0xb6 => gb_or8(
                    ctx,
                    interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
                ),
                0xb7 => gb_or8(ctx, (*ctx).af.bytes().a),
                0xf6 => gb_or8(ctx, fetch_byte(ctx)),
                0xb8 => gb_cp8(ctx, (*ctx).bc.bytes().b),
                0xb9 => gb_cp8(ctx, (*ctx).bc.bytes().c),
                0xba => gb_cp8(ctx, (*ctx).de.bytes().d),
                0xbb => gb_cp8(ctx, (*ctx).de.bytes().e),
                0xbc => gb_cp8(ctx, (*ctx).hl.bytes().h),
                0xbd => gb_cp8(ctx, (*ctx).hl.bytes().l),
                0xbe => gb_cp8(
                    ctx,
                    interpreter_final_read8(ctx, (*ctx).hl.word, &mut cycles),
                ),
                0xbf => gb_cp8(ctx, (*ctx).af.bytes().a),
                0xfe => gb_cp8(ctx, fetch_byte(ctx)),
                0x03 => {
                    gbrt_timed_inc16(ctx, &raw mut (*ctx).bc.word);
                    cycles = 0;
                }
                0x13 => {
                    gbrt_timed_inc16(ctx, &raw mut (*ctx).de.word);
                    cycles = 0;
                }
                0x23 => {
                    gbrt_timed_inc16(ctx, &raw mut (*ctx).hl.word);
                    cycles = 0;
                }
                0x33 => {
                    gbrt_timed_inc16(ctx, &raw mut (*ctx).sp);
                    cycles = 0;
                }
                0x0b => {
                    gbrt_timed_dec16(ctx, &raw mut (*ctx).bc.word);
                    cycles = 0;
                }
                0x1b => {
                    gbrt_timed_dec16(ctx, &raw mut (*ctx).de.word);
                    cycles = 0;
                }
                0x2b => {
                    gbrt_timed_dec16(ctx, &raw mut (*ctx).hl.word);
                    cycles = 0;
                }
                0x3b => {
                    gbrt_timed_dec16(ctx, &raw mut (*ctx).sp);
                    cycles = 0;
                }
                0x09 => gb_add16(ctx, (*ctx).bc.word),
                0x19 => gb_add16(ctx, (*ctx).de.word),
                0x29 => gb_add16(ctx, (*ctx).hl.word),
                0x39 => gb_add16(ctx, (*ctx).sp),
                0xe8 => {
                    let immediate_addr = (*ctx).pc;
                    (*ctx).pc = (*ctx).pc.wrapping_add(1);
                    gbrt_timed_add_sp(ctx, immediate_addr);
                    cycles = 0;
                }
                0xf8 => {
                    let immediate_addr = (*ctx).pc;
                    (*ctx).pc = (*ctx).pc.wrapping_add(1);
                    gbrt_timed_ld_hl_sp_n(ctx, immediate_addr);
                    cycles = 0;
                }
                // Taken transfers end the session and return to native dispatch.
                0xc3 => {
                    let dest: u16 = interpreter_read_imm16_timed(ctx);
                    trace_target!(dest);
                    gbrt_timed_jump(ctx, dest, 4);
                    finish!();
                }
                0xe9 => {
                    trace_target!((*ctx).hl.word);
                    gbrt_timed_jump(ctx, (*ctx).hl.word, cycles);
                    finish!();
                }
                0xc2 => jump_if!((*ctx).f_z == 0),
                0xca => jump_if!((*ctx).f_z != 0),
                0xd2 => jump_if!((*ctx).f_c == 0),
                0xda => jump_if!((*ctx).f_c != 0),
                0x18 => {
                    let off: i8 = fetch_byte(ctx) as i8;
                    let dest: u16 = (*ctx).pc.wrapping_add_signed(i16::from(off));
                    trace_target!(dest);
                    (*ctx).pc = dest;
                    gb_tick(ctx, cycles as u32);
                    finish!();
                }
                0x20 => relative_if!((*ctx).f_z == 0),
                0x28 => relative_if!((*ctx).f_z != 0),
                0x30 => relative_if!((*ctx).f_c == 0),
                0x38 => relative_if!((*ctx).f_c != 0),
                0xcd => {
                    let dest: u16 = interpreter_read_imm16_timed(ctx);
                    trace_target!(dest);
                    gbrt_timed_call_after_imm16(ctx, dest, (*ctx).pc);
                    finish!();
                }
                0xc4 => call_if!((*ctx).f_z == 0),
                0xcc => call_if!((*ctx).f_z != 0),
                0xd4 => call_if!((*ctx).f_c == 0),
                0xdc => call_if!((*ctx).f_c != 0),
                0xc9 => {
                    gbrt_timed_ret(ctx);
                    finish!();
                }
                0xc0 => return_if!((*ctx).f_z == 0),
                0xc8 => return_if!((*ctx).f_z != 0),
                0xd0 => return_if!((*ctx).f_c == 0),
                0xd8 => return_if!((*ctx).f_c != 0),
                0xd9 => {
                    gbrt_timed_reti(ctx);
                    finish!();
                }
                0xc7 => restart!(0),
                0xcf => restart!(0x8),
                0xd7 => restart!(0x10),
                0xdf => restart!(0x18),
                0xe7 => restart!(0x20),
                0xef => restart!(0x28),
                0xf7 => restart!(0x30),
                0xff => restart!(0x38),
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
                0xcb => {
                    let cb_op = fetch_byte(ctx);
                    cycles = CB_OPCODE_CYCLES[cb_op as usize];
                    let reg = cb_op & 7;
                    let bit = (cb_op >> 3) & 7;
                    let memory_operand: bool = reg as i32 == 6;
                    let memory_rmw: bool = memory_operand as i32 != 0
                        && !(cb_op as i32 >= 0x40 && (cb_op as i32) < 0x80);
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
                    // BIT only reads. The other three groups complete a
                    // register write or the four remaining bus cycles.
                    macro_rules! write_back {
                        () => {{
                            if memory_rmw {
                                gbrt_timed_bus_rmw_write8(ctx, memory_target, val);
                                cycles = 0;
                            } else {
                                set_reg8(ctx, reg, val);
                            }
                        }};
                    }
                    if cb_op < 0x40 {
                        match bit {
                            0x00 => val = gb_rlc(ctx, val),
                            0x01 => val = gb_rrc(ctx, val),
                            0x02 => val = gb_rl(ctx, val),
                            0x03 => val = gb_rr(ctx, val),
                            0x04 => val = gb_sla(ctx, val),
                            0x05 => val = gb_sra(ctx, val),
                            0x06 => val = gb_swap(ctx, val),
                            0x07 => val = gb_srl(ctx, val),
                            _ => {}
                        }
                        write_back!();
                    } else if cb_op < 0x80 {
                        gb_bit(ctx, bit, val);
                    } else if cb_op < 0xc0 {
                        val &= !(1 << bit);
                        write_back!();
                    } else {
                        val |= 1 << bit;
                        write_back!();
                    }
                }
            }
            gb_tick(ctx, u32::from(cycles));
            if (*ctx).control.bytes.single_step_mode != 0 {
                finish!();
            }
        }
    }
    gbrt_finish_interpreter_session(ctx, entry_bank, addr, instructions_executed, entry_cycles);
}
