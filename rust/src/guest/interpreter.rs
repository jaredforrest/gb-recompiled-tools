//! Single-step and fallback execution for the LR35902.
//! Bus and tick calls can re-enter the runtime. Never hold a register
//! borrow across a call that can execute guest hardware.
use super::state::{GBContext, GBPPU, GB_MODEL_DMG};
include!("interpreter/bindings.rs");
include!("timed_bus.rs");
#[inline]
unsafe extern "C" fn gbrt_timed_bus_rmw_write8(ctx: *mut GBContext, addr: u16, value: u8) {
    gb_write8(ctx, addr, value);
    gb_tick(ctx, 4);
}
include!("interpreter/operands.rs");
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
    while (*ctx).control.bytes.stopped == 0 {
        instructions_executed = instructions_executed.wrapping_add(1);
        begin_instruction(ctx);
        if !execute_stub(ctx) {
            // INTERPRETER_FETCH_HOOK
            // The HALT bug suppresses just this fetch's increment.
            let opcode = if (*ctx).halt_bug != 0 {
                let byte = gb_read8(ctx, (*ctx).pc);
                (*ctx).halt_bug = 0;
                byte
            } else {
                fetch_byte(ctx)
            };
            let Some(cycles) = execute_opcode(ctx, opcode) else {
                break;
            };
            gb_tick(ctx, u32::from(cycles));
        }
        if (*ctx).control.bytes.single_step_mode != 0 {
            break;
        }
    }
    gbrt_finish_interpreter_session(ctx, entry_bank, addr, instructions_executed, entry_cycles);
}

#[inline]
unsafe fn begin_instruction(ctx: *mut GBContext) {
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
}

#[inline]
unsafe fn execute_stub(ctx: *mut GBContext) -> bool {
    (*ctx).halt_bug == 0
        && ((*ctx).pc as i32 >= 0xff00
            && ((*ctx).pc as i32) < 0xff80
            && gbrt_try_execute_highmem_stub(ctx, (*ctx).pc) as i32 != 0
            || (*ctx).pc as i32 >= 0xff80
                && (*ctx).pc as i32 <= 0xfffe
                && gbrt_try_execute_hram_stub(ctx, (*ctx).pc) as i32 != 0
            || (*ctx).pc as i32 >= 0xc000
                && ((*ctx).pc as i32) < 0xffff
                && gbrt_try_execute_ram_stub(ctx, (*ctx).pc) as i32 != 0)
}

include!("interpreter/loads.rs");
include!("interpreter/indirect.rs");
include!("interpreter/arithmetic.rs");
include!("interpreter/logic.rs");
include!("interpreter/flags.rs");
include!("interpreter/stack.rs");
include!("interpreter/increment.rs");
include!("interpreter/words.rs");
include!("interpreter/branches.rs");
include!("interpreter/prefixed.rs");
include!("interpreter/decode.rs");
