extern "C" {
    fn gb_interpret(ctx: *mut GBContext, addr: u16);
    fn gbrt_data_mod_unload(context: *mut GBContext);
    fn gbrt_data_mod_read_rom(
        context: *const GBContext,
        physical_offset: size_t,
        original: bool,
    ) -> u8;
    fn gbrt_port_detach(context: *mut GBContext);
    fn ppu_init(ppu: *mut GBPPU);
    fn ppu_reset(ppu: *mut GBPPU, ctx: *const GBContext);
    fn ppu_tick(ppu: *mut GBPPU, ctx: *mut GBContext, cycles: u32);
    fn ppu_cycles_until_next_event(ppu: *const GBPPU, ctx: *const GBContext) -> u32;
    fn ppu_read_register(ppu: *mut GBPPU, addr: u16) -> u8;
    fn ppu_write_register(ppu: *mut GBPPU, ctx: *mut GBContext, addr: u16, value: u8);
    fn ppu_clear_frame_ready(ppu: *mut GBPPU);
    fn ppu_get_framebuffer(ppu: *mut GBPPU) -> *const u32;
    fn gb_audio_create() -> *mut ::core::ffi::c_void;
    fn gb_audio_destroy(apu: *mut ::core::ffi::c_void);
    fn gb_audio_reset(apu: *mut ::core::ffi::c_void);
    fn gb_audio_read(ctx: *mut GBContext, addr: u16) -> u8;
    fn gb_audio_write(ctx: *mut GBContext, addr: u16, value: u8);
    fn gb_audio_cycles_until_sample(apu: *const ::core::ffi::c_void) -> u32;
    fn gb_audio_step_timed(
        ctx: *mut GBContext,
        old_div: u16,
        cpu_cycles: u32,
        double_speed: bool,
        system_cycle_remainder: u8,
    );
    fn gb_audio_div_reset(apu: *mut ::core::ffi::c_void, old_div: u16, double_speed: bool);
    fn gb_audio_read_pcm12(apu: *mut ::core::ffi::c_void) -> u8;
    fn gb_audio_read_pcm34(apu: *mut ::core::ffi::c_void) -> u8;
    fn gb_audio_state_size() -> size_t;
    fn gb_audio_save_state(
        apu: *const ::core::ffi::c_void,
        out_data: *mut ::core::ffi::c_void,
        size: size_t,
    ) -> bool;
    fn gb_audio_load_state(
        apu: *mut ::core::ffi::c_void,
        data: *const ::core::ffi::c_void,
        size: size_t,
    ) -> bool;
    fn audio_stats_init();
    static mut g_joypad_buttons: u8;
    static mut g_joypad_dpad: u8;
    fn video_changed(_: *const GBContext, _: u32);
    fn ink_sample(_: *mut GBContext, _: i16, _: i16);
    #[cfg_attr(target_arch = "xtensa", link_name = "ink_stderr")]
    static mut stderr: *mut ::core::ffi::c_void;
    fn time(_: *mut time_t) -> time_t;
    fn free(_: *mut ::core::ffi::c_void);
    fn exit(_: i32) -> !;
    fn calloc(_: size_t, _: size_t) -> *mut ::core::ffi::c_void;
    fn malloc(_: size_t) -> *mut ::core::ffi::c_void;
    fn fflush(_: *mut ::core::ffi::c_void) -> i32;
    fn snprintf(_: *mut ::core::ffi::c_char, _: size_t, _: *const ::core::ffi::c_char, ...) -> i32;
    fn ferror(_: *mut ::core::ffi::c_void) -> i32;
    fn fclose(_: *mut ::core::ffi::c_void) -> i32;
    fn fprintf(_: *mut ::core::ffi::c_void, _: *const ::core::ffi::c_char, ...) -> i32;
    fn printf(_: *const ::core::ffi::c_char, ...) -> i32;
    fn fopen(
        _: *const ::core::ffi::c_char,
        _: *const ::core::ffi::c_char,
    ) -> *mut ::core::ffi::c_void;
    fn fread(
        _: *mut ::core::ffi::c_void,
        _: size_t,
        _: size_t,
        _: *mut ::core::ffi::c_void,
    ) -> size_t;
    fn fwrite(
        _: *const ::core::ffi::c_void,
        _: size_t,
        _: size_t,
        _: *mut ::core::ffi::c_void,
    ) -> size_t;
    fn memset(_: *mut ::core::ffi::c_void, _: i32, _: size_t) -> *mut ::core::ffi::c_void;
    fn memcpy(
        _: *mut ::core::ffi::c_void,
        _: *const ::core::ffi::c_void,
        _: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn memchr(_: *const ::core::ffi::c_void, _: i32, _: size_t) -> *mut ::core::ffi::c_void;
    fn strcmp(_: *const ::core::ffi::c_char, _: *const ::core::ffi::c_char) -> i32;
    fn memcmp(_: *const ::core::ffi::c_void, _: *const ::core::ffi::c_void, _: size_t) -> i32;
    fn strchr(_: *const ::core::ffi::c_char, _: i32) -> *mut ::core::ffi::c_char;
    fn strdup(_: *const ::core::ffi::c_char) -> *mut ::core::ffi::c_char;
    fn strcpy(
        _: *mut ::core::ffi::c_char,
        _: *const ::core::ffi::c_char,
    ) -> *mut ::core::ffi::c_char;
    fn getenv(_: *const ::core::ffi::c_char) -> *mut ::core::ffi::c_char;
    fn strtoull(
        _: *const ::core::ffi::c_char,
        _: *mut *mut ::core::ffi::c_char,
        _: i32,
    ) -> ::core::ffi::c_ulonglong;
    fn remove(_: *const ::core::ffi::c_char) -> i32;
}
