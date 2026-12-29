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
