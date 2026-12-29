use super::state::*;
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
pub type size_t = usize;
pub type FILE = ();
pub type time_t = ::core::ffi::c_longlong;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBRTCPersistedState {
    pub saved_unix_time: u64,
    pub cycle_remainder: u64,
    pub s: u8,
    pub m: u8,
    pub h: u8,
    pub dl: u8,
    pub dh: u8,
    pub latched_s: u8,
    pub latched_m: u8,
    pub latched_h: u8,
    pub latched_dl: u8,
    pub latched_dh: u8,
    pub latch_state: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBSavestateFileHeader {
    pub magic: u32,
    pub version: u32,
    pub rom_hash: u64,
    pub rom_size: u32,
    pub eram_size: u32,
    pub wram_size: u32,
    pub vram_size: u32,
    pub oam_size: u32,
    pub hram_size: u32,
    pub io_size: u32,
    pub ppu_size: u32,
    pub apu_size: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBSavestateCoreState {
    pub af: u16,
    pub bc: u16,
    pub de: u16,
    pub hl: u16,
    pub sp: u16,
    pub pc: u16,
    pub f_z: u8,
    pub f_n: u8,
    pub f_h: u8,
    pub f_c: u8,
    pub ime: u8,
    pub ime_pending: u8,
    pub halted: u8,
    pub stopped: u8,
    pub stop_mode_active: u8,
    pub halt_bug: u8,
    pub single_step_mode: u8,
    pub cgb_double_speed: u8,
    pub cgb_system_cycle_remainder: u8,
    pub config: GBConfig,
    pub save_id: [::core::ffi::c_char; 64],
    pub rom_bank: u16,
    pub ram_bank: u8,
    pub wram_bank: u8,
    pub vram_bank: u8,
    pub mbc_type: u8,
    pub ram_enabled: u8,
    pub mbc_mode: u8,
    pub rom_bank_low: u8,
    pub rom_bank_upper: u8,
    pub mbc1_multicart: u8,
    pub rtc_mode: u8,
    pub rtc_reg: u8,
    pub last_joypad: u8,
    pub used_dispatch_fallback: u8,
    pub dispatch_fallback_bank: u16,
    pub has_unimplemented_interpreter_opcode: u8,
    pub last_unimplemented_opcode: u8,
    pub last_unimplemented_bank: u16,
    pub frame_first_fallback_bank: u16,
    pub frame_last_fallback_bank: u16,
    pub dispatch_fallback_addr: u16,
    pub frame_first_fallback_addr: u16,
    pub frame_last_fallback_addr: u16,
    pub div_counter: u16,
    pub tima_reload_pending: u8,
    pub dma: DmaState,
    pub hdma: HdmaState,
    pub serial_transfer: SerialTransfer,
    pub rtc: RtcState,
    pub cycles: u32,
    pub total_cycles: u64,
    pub frame_cycles: u32,
    pub last_sync_cycles: u32,
    pub run_cycle_budget: u32,
    pub run_cycle_budget_start: u32,
    pub frame_done: u8,
    pub lcd_off_active: u8,
    pub lcd_off_start_cycles: u32,
    pub lcd_off_start_frame_cycles: u32,
    pub frame_lcd_off_cycles: u32,
    pub frame_lcd_transition_count: u32,
    pub frame_lcd_off_span_count: u32,
    pub last_lcd_off_span_cycles: u32,
    pub total_lcd_off_cycles: u64,
    pub total_lcd_transition_count: u64,
    pub total_lcd_off_span_count: u64,
    pub frame_dispatch_fallbacks: u32,
    pub total_dispatch_fallbacks: u64,
    pub total_interpreter_entries: u64,
    pub total_interpreter_instructions: u64,
    pub total_interpreter_cycles: u64,
    pub frame_interpreter_instructions: u64,
    pub frame_interpreter_cycles: u64,
    pub last_unimplemented_addr: u16,
    pub interpreter_hotspots: [GBInterpreterHotspot; 16],
    pub completed_frames: u64,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct CpuWindow {
    pub owner: *mut GBContext,
    pub dispatch: *mut GBContext,
    pub span: u32,
    pub vram_safe: bool,
}
pub type GBDMABus = u32;
pub const GB_DMA_BUS_WRAM: GBDMABus = 3;
pub const GB_DMA_BUS_VRAM: GBDMABus = 2;
pub const GB_DMA_BUS_CARTRIDGE: GBDMABus = 1;
pub const GB_DMA_BUS_NONE: GBDMABus = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct TraceSnapshot {
    pub pc: u16,
    pub bank: u16,
    pub raw: u16,
    pub regs: [u16; 10],
    pub remaining: u32,
    pub high: [u8; 127],
    pub padding: u8,
    pub low: [u8; 8192],
}
include!("timed_bus.rs");
#[inline]
unsafe extern "C" fn ppu_mode_name(mode: i32) -> *const ::core::ffi::c_char {
    match mode {
        0 => return b"HBLANK\0" as *const u8 as *const ::core::ffi::c_char,
        1 => return b"VBLANK\0" as *const u8 as *const ::core::ffi::c_char,
        2 => return b"OAM\0" as *const u8 as *const ::core::ffi::c_char,
        3 => return b"DRAW\0" as *const u8 as *const ::core::ffi::c_char,
        _ => return b"UNKNOWN\0" as *const u8 as *const ::core::ffi::c_char,
    };
}
#[no_mangle]
pub static mut gbrt_trace_enabled: bool = false;
#[no_mangle]
pub static mut gbrt_log_lcd_transitions: bool = false;
#[no_mangle]
pub static mut gbrt_dispatch_fallback_tracking_enabled: bool = false;
#[no_mangle]
pub static mut gbrt_rgb_framebuffer_enabled: bool = true;
#[no_mangle]
pub static mut gbrt_benchmark_fast_tick_enabled: bool = false;
#[no_mangle]
pub static mut gbrt_force_scalar_timer: bool = false;
#[no_mangle]
pub static mut gbrt_force_eager_audio: bool = false;
#[no_mangle]
pub static mut gbrt_visibility_estimator_enabled: bool = false;
#[no_mangle]
pub static mut gbrt_test_breakpoint_enabled: bool = false;
#[no_mangle]
pub static mut gbrt_instruction_count: u64 = 0;
#[no_mangle]
pub static mut gbrt_instruction_limit: u64 = 0;
#[no_mangle]
pub static mut gbrt_instruction_limit_callback: Option<unsafe extern "C" fn() -> ()> = None;
static mut gbrt_trace_filename: *mut ::core::ffi::c_char =
    ::core::ptr::null::<::core::ffi::c_char>() as *mut ::core::ffi::c_char;
static mut gbrt_ppu_trace_config_loaded: bool = false;
static mut gbrt_ppu_trace_filename: *mut ::core::ffi::c_char =
    ::core::ptr::null::<::core::ffi::c_char>() as *mut ::core::ffi::c_char;
static mut gbrt_ppu_trace_start_frame: u64 = 0;
static mut gbrt_ppu_trace_end_frame: u64 = 0;
include!("rtc_format.rs");
unsafe extern "C" fn gbrt_compare_hotspots_desc(
    lhs: *const GBInterpreterHotspot,
    rhs: *const GBInterpreterHotspot,
) -> i32 {
    if (*lhs).valid as i32 != (*rhs).valid as i32 {
        return if (*lhs).valid as i32 != 0 { -(1) } else { 1 };
    }
    if (*lhs).valid == 0 && (*rhs).valid == 0 {
        return 0;
    }
    if (*lhs).cycles != (*rhs).cycles {
        return if (*lhs).cycles > (*rhs).cycles {
            -(1)
        } else {
            1
        };
    }
    if (*lhs).entries != (*rhs).entries {
        return if (*lhs).entries > (*rhs).entries {
            -(1)
        } else {
            1
        };
    }
    if (*lhs).instructions != (*rhs).instructions {
        return if (*lhs).instructions > (*rhs).instructions {
            -(1)
        } else {
            1
        };
    }
    if (*lhs).bank as i32 != (*rhs).bank as i32 {
        return if ((*lhs).bank as i32) < (*rhs).bank as i32 {
            -(1)
        } else {
            1
        };
    }
    if (*lhs).addr as i32 != (*rhs).addr as i32 {
        return if ((*lhs).addr as i32) < (*rhs).addr as i32 {
            -(1)
        } else {
            1
        };
    }
    return 0;
}
unsafe extern "C" fn gbrt_sort_interpreter_hotspots(ctx: *mut GBContext) {
    if ctx.is_null() {
        return;
    }
    let mut i: size_t = 1;
    while i < 16 {
        let mut candidate: GBInterpreterHotspot = (*ctx).interpreter_hotspots[i as usize];
        let mut j: size_t = i;
        while j > 0
            && gbrt_compare_hotspots_desc(
                &raw mut candidate,
                (&raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot)
                    .offset(j.wrapping_sub(1) as isize)
                    as *mut GBInterpreterHotspot,
            ) < 0
        {
            (*ctx).interpreter_hotspots[j as usize] =
                (*ctx).interpreter_hotspots[j.wrapping_sub(1) as usize];
            j = j.wrapping_sub(1);
        }
        (*ctx).interpreter_hotspots[j as usize] = candidate;
        i = i.wrapping_add(1);
    }
}
unsafe extern "C" fn gbrt_find_or_allocate_interpreter_hotspot(
    ctx: *mut GBContext,
    bank: u16,
    addr: u16,
) -> size_t {
    let mut replacement: size_t = 0;
    let mut i: size_t = 0;
    while i < 16 {
        let hotspot: *mut GBInterpreterHotspot =
            (&raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot).offset(i as isize)
                as *mut GBInterpreterHotspot;
        if (*hotspot).valid as i32 != 0
            && (*hotspot).bank as i32 == bank as i32
            && (*hotspot).addr as i32 == addr as i32
        {
            return i;
        }
        if (*hotspot).valid == 0 {
            (*hotspot).valid = 1;
            (*hotspot).bank = bank;
            (*hotspot).addr = addr;
            (*hotspot).entries = 0;
            (*hotspot).instructions = 0;
            (*hotspot).cycles = 0;
            (*hotspot).last_frame = 0;
            return i;
        }
        if gbrt_compare_hotspots_desc(
            hotspot,
            (&raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot)
                .offset(replacement as isize) as *mut GBInterpreterHotspot,
        ) > 0
        {
            replacement = i;
        }
        i = i.wrapping_add(1);
    }
    memset(
        (&raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot)
            .offset(replacement as isize) as *mut GBInterpreterHotspot
            as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBInterpreterHotspot>() as size_t,
    );
    (*ctx).interpreter_hotspots[replacement as usize].valid = 1;
    (*ctx).interpreter_hotspots[replacement as usize].bank = bank;
    (*ctx).interpreter_hotspots[replacement as usize].addr = addr;
    return replacement;
}
unsafe extern "C" fn gbrt_load_ppu_trace_config() {
    if gbrt_ppu_trace_config_loaded {
        return;
    }
    gbrt_ppu_trace_config_loaded = true;
    let trace_path: *const ::core::ffi::c_char =
        getenv(b"GBRT_PPU_TRACE\0" as *const u8 as *const ::core::ffi::c_char);
    if !trace_path.is_null() && *trace_path.add(0) as i32 != '\0' as i32 {
        gbrt_ppu_trace_filename = strdup(trace_path);
    }
    let frame_spec: *const ::core::ffi::c_char =
        getenv(b"GBRT_PPU_TRACE_FRAMES\0" as *const u8 as *const ::core::ffi::c_char);
    if frame_spec.is_null() || *frame_spec.add(0) as i32 == '\0' as i32 {
        return;
    }
    let spec_copy: *mut ::core::ffi::c_char = strdup(frame_spec);
    if spec_copy.is_null() {
        return;
    }
    let dash: *mut ::core::ffi::c_char = strchr(spec_copy, '-' as i32);
    if !dash.is_null() {
        *dash = '\0' as i32 as ::core::ffi::c_char;
        gbrt_ppu_trace_start_frame = strtoull(
            spec_copy,
            ::core::ptr::null_mut::<*mut ::core::ffi::c_char>(),
            10,
        ) as u64;
        gbrt_ppu_trace_end_frame = strtoull(
            dash.add(1),
            ::core::ptr::null_mut::<*mut ::core::ffi::c_char>(),
            10,
        ) as u64;
    } else {
        gbrt_ppu_trace_start_frame = strtoull(
            spec_copy,
            ::core::ptr::null_mut::<*mut ::core::ffi::c_char>(),
            10,
        ) as u64;
        gbrt_ppu_trace_end_frame = gbrt_ppu_trace_start_frame;
    }
    free(spec_copy as *mut ::core::ffi::c_void);
}
unsafe extern "C" fn gbrt_ppu_trace_enabled_for_frame(
    ctx: *const GBContext,
    frame_index: u64,
) -> bool {
    if ctx.is_null() || (*ctx).ppu_trace_file.is_null() || gbrt_ppu_trace_filename.is_null() {
        return false;
    }
    if gbrt_ppu_trace_start_frame == 0 && gbrt_ppu_trace_end_frame == 0 {
        return true;
    }
    return frame_index >= gbrt_ppu_trace_start_frame && frame_index <= gbrt_ppu_trace_end_frame;
}
unsafe extern "C" fn gbrt_log_oam_write(
    ctx: *mut GBContext,
    addr: u16,
    value: u8,
    accepted: u8,
    reason: *const ::core::ffi::c_char,
) {
    let frame_index: u64 = if !ctx.is_null() {
        (*ctx).completed_frames.wrapping_add(1)
    } else {
        0
    };
    if !gbrt_ppu_trace_enabled_for_frame(ctx, frame_index) {
        return;
    }
    fprintf(
        (*ctx).ppu_trace_file as *mut ::core::ffi::c_void,
        b"[OAM-WRITE] frame=%llu cyc=%u pc=%04X bank=%u ly=%u mode=%u addr=%04X val=%02X accepted=%u reason=%s\n\0"
            as *const u8 as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        (*ctx).pc as i32,
        gb_resolve_rom_bank(ctx, (*ctx).pc) as u32,
        *(*ctx).io.add(0x44) as i32,
        *(*ctx).io.add(0x41) as i32
            & 0x3,
        addr as i32,
        value as i32,
        accepted as i32,
        if !reason.is_null() {
            reason
        } else {
            b"-\0" as *const u8 as *const ::core::ffi::c_char
        },
    );
}
unsafe extern "C" fn gbrt_log_dma_start(ctx: *mut GBContext, source_high: u8) {
    let frame_index: u64 = if !ctx.is_null() {
        (*ctx).completed_frames.wrapping_add(1)
    } else {
        0
    };
    if !gbrt_ppu_trace_enabled_for_frame(ctx, frame_index) {
        return;
    }
    fprintf(
        (*ctx).ppu_trace_file as *mut ::core::ffi::c_void,
        b"[DMA-START] frame=%llu cyc=%u pc=%04X bank=%u ly=%u mode=%u src=%02X00\n\0" as *const u8
            as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        (*ctx).pc as i32,
        gb_resolve_rom_bank(ctx, (*ctx).pc) as u32,
        *(*ctx).io.add(0x44) as i32,
        *(*ctx).io.add(0x41) as i32 & 0x3,
        source_high as i32,
    );
}
unsafe extern "C" fn gbrt_log_vram_write(
    ctx: *mut GBContext,
    addr: u16,
    value: u8,
    accepted: u8,
    reason: *const ::core::ffi::c_char,
) {
    let frame_index: u64 = if !ctx.is_null() {
        (*ctx).completed_frames.wrapping_add(1)
    } else {
        0
    };
    if !gbrt_ppu_trace_enabled_for_frame(ctx, frame_index) {
        return;
    }
    fprintf(
        (*ctx).ppu_trace_file as *mut ::core::ffi::c_void,
        b"[VRAM-WRITE] frame=%llu cyc=%u pc=%04X bank=%u ly=%u mode=%u addr=%04X val=%02X accepted=%u reason=%s\n\0"
            as *const u8 as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        (*ctx).pc as i32,
        gb_resolve_rom_bank(ctx, (*ctx).pc) as u32,
        *(*ctx).io.add(0x44) as i32,
        *(*ctx).io.add(0x41) as i32
            & 0x3,
        addr as i32,
        value as i32,
        accepted as i32,
        if !reason.is_null() {
            reason
        } else {
            b"-\0" as *const u8 as *const ::core::ffi::c_char
        },
    );
}
unsafe extern "C" fn gb_cart_type_has_battery(type_0: u8) -> bool {
    match type_0 as i32 {
        3 | 6 | 9 | 13 | 15 | 16 | 19 | 27 | 30 | 34 | 255 => {
            return true;
        }
        _ => {}
    }
    return false;
}
unsafe extern "C" fn gb_cart_type_has_rtc(type_0: u8) -> bool {
    match type_0 as i32 {
        15 | 16 => return true,
        _ => {}
    }
    return false;
}
unsafe extern "C" fn gb_context_get_rom_title(
    ctx: *const GBContext,
    title: *mut ::core::ffi::c_char,
) {
    memset(title as *mut ::core::ffi::c_void, 0, 17);
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size <= 0x143 {
        strcpy(
            title as *mut ::core::ffi::c_char,
            b"UNKNOWN_GAME\0" as *const u8 as *const ::core::ffi::c_char,
        );
        return;
    }
    memcpy(
        title as *mut ::core::ffi::c_void,
        (*ctx).rom.add(0x134) as *mut u8 as *const ::core::ffi::c_void,
        16,
    );
    let mut i: i32 = 0;
    while i < 16 {
        if *title.offset(i as isize) as i32 == 0
            || (*title.offset(i as isize) as i32) < 32
            || *title.offset(i as isize) as i32 > 126
        {
            *title.offset(i as isize) = 0 as ::core::ffi::c_char;
        }
        i += 1;
    }
    if *title.add(0) as i32 == 0 {
        strcpy(
            title as *mut ::core::ffi::c_char,
            b"UNKNOWN_GAME\0" as *const u8 as *const ::core::ffi::c_char,
        );
    }
}
unsafe extern "C" fn gb_context_get_save_id(
    ctx: *const GBContext,
    save_id: *mut ::core::ffi::c_char,
) {
    if save_id.is_null() {
        return;
    }
    memset(save_id as *mut ::core::ffi::c_void, 0, 64);
    if !ctx.is_null() && (*ctx).save_id[0] as i32 != 0 {
        snprintf(
            save_id as *mut ::core::ffi::c_char,
            64,
            b"%s\0" as *const u8 as *const ::core::ffi::c_char,
            &raw const (*ctx).save_id as *const ::core::ffi::c_char,
        );
        return;
    }
    let mut title: [::core::ffi::c_char; 17] = [0; 17];
    gb_context_get_rom_title(ctx, &raw mut title as *mut ::core::ffi::c_char);
    snprintf(
        save_id as *mut ::core::ffi::c_char,
        64,
        b"%s\0" as *const u8 as *const ::core::ffi::c_char,
        &raw mut title as *mut ::core::ffi::c_char,
    );
}
unsafe extern "C" fn gb_save_id_differs_from_legacy_title(
    ctx: *const GBContext,
    save_id: *const ::core::ffi::c_char,
) -> bool {
    let mut legacy_title: [::core::ffi::c_char; 17] = [0; 17];
    gb_context_get_rom_title(ctx, &raw mut legacy_title as *mut ::core::ffi::c_char);
    return strcmp(save_id, &raw mut legacy_title as *mut ::core::ffi::c_char) != 0;
}
unsafe extern "C" fn gb_rtc_reset(ctx: *mut GBContext) {
    if ctx.is_null() {
        return;
    }
    memset(
        &raw mut (*ctx).rtc as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<RtcState>() as size_t,
    );
    (*ctx).rtc.active = true;
}
unsafe extern "C" fn gb_rtc_refresh_latch(ctx: *mut GBContext) {
    if ctx.is_null() {
        return;
    }
    (*ctx).rtc.latched_s = (*ctx).rtc.s;
    (*ctx).rtc.latched_m = (*ctx).rtc.m;
    (*ctx).rtc.latched_h = (*ctx).rtc.h;
    (*ctx).rtc.latched_dl = (*ctx).rtc.dl;
    (*ctx).rtc.latched_dh = (*ctx).rtc.dh;
}
unsafe extern "C" fn gb_context_current_unix_time(ctx: *const GBContext) -> u64 {
    if !ctx.is_null() && (*ctx).config.rtc_unix_time_override_enabled as i32 != 0 {
        return (*ctx).config.rtc_unix_time_override;
    }
    let now: time_t = time(::core::ptr::null_mut::<time_t>());
    return if now == -(1) as time_t || now < 0 as time_t {
        0
    } else {
        now as u64
    };
}
unsafe extern "C" fn gb_rtc_advance_seconds(ctx: *mut GBContext, elapsed_seconds: u64) {
    if ctx.is_null() || elapsed_seconds == 0 {
        return;
    }
    let mut total: u64 = ((*ctx).rtc.s as u64).wrapping_add(elapsed_seconds);
    (*ctx).rtc.s = total.wrapping_rem(60) as u8;
    total = ((*ctx).rtc.m as u64).wrapping_add(total.wrapping_div(60));
    (*ctx).rtc.m = total.wrapping_rem(60) as u8;
    total = ((*ctx).rtc.h as u64).wrapping_add(total.wrapping_div(60));
    (*ctx).rtc.h = total.wrapping_rem(24) as u8;
    let mut days: u64 = (((*ctx).rtc.dl as u32 | ((*ctx).rtc.dh as u32 & 0x1) << 8) as u64)
        .wrapping_add(total.wrapping_div(24));
    let mut dh: u8 = ((*ctx).rtc.dh as u32 & 0x40) as u8;
    if (*ctx).rtc.dh as u32 & 0x80 != 0 || days > 0x1ff {
        dh = (dh as u32 | 0x80) as u8;
    }
    days &= 0x1ff;
    (*ctx).rtc.dl = (days & 0xff) as u8;
    (*ctx).rtc.dh = (dh as u64 | days >> 8 & 0x1) as u8;
    (*ctx).rtc.active = (*ctx).rtc.dh as u32 & 0x40 == 0;
    gb_rtc_refresh_latch(ctx);
}
unsafe extern "C" fn gb_context_try_load_battery_ram(ctx: *mut GBContext) -> bool {
    if ctx.is_null()
        || (*ctx).rom.is_null()
        || (*ctx).rom_size <= 0x149
        || (*ctx).eram.is_null()
        || (*ctx).eram_size == 0
    {
        return false;
    }
    if (*ctx).callbacks.load_battery_ram.is_none() {
        return false;
    }
    if !gb_cart_type_has_battery(*(*ctx).rom.add(0x147)) {
        return false;
    }
    let mut save_id: [::core::ffi::c_char; 64] = [0; 64];
    gb_context_get_save_id(ctx, &raw mut save_id as *mut ::core::ffi::c_char);
    if (*ctx)
        .callbacks
        .load_battery_ram
        .expect("non-null function pointer")(
        ctx,
        &raw mut save_id as *mut ::core::ffi::c_char,
        (*ctx).eram as *mut ::core::ffi::c_void,
        (*ctx).eram_size,
    ) {
        printf(
            b"[GBRT] Loaded battery RAM for '%s'\n\0" as *const u8 as *const ::core::ffi::c_char,
            &raw mut save_id as *mut ::core::ffi::c_char,
        );
        return true;
    }
    if (*ctx).save_id[0] as i32 != 0
        && gb_save_id_differs_from_legacy_title(ctx, &raw mut save_id as *mut ::core::ffi::c_char)
            as i32
            != 0
    {
        let mut legacy_title: [::core::ffi::c_char; 17] = [0; 17];
        gb_context_get_rom_title(ctx, &raw mut legacy_title as *mut ::core::ffi::c_char);
        if (*ctx)
            .callbacks
            .load_battery_ram
            .expect("non-null function pointer")(
            ctx,
            &raw mut legacy_title as *mut ::core::ffi::c_char,
            (*ctx).eram as *mut ::core::ffi::c_void,
            (*ctx).eram_size,
        ) {
            printf(
                b"[GBRT] Loaded battery RAM for '%s' via legacy title fallback\n\0" as *const u8
                    as *const ::core::ffi::c_char,
                &raw mut legacy_title as *mut ::core::ffi::c_char,
            );
            return true;
        }
    }
    return false;
}
unsafe extern "C" fn gb_context_try_load_rtc(ctx: *mut GBContext) -> bool {
    if ctx.is_null()
        || (*ctx).rom.is_null()
        || (*ctx).rom_size <= 0x149
        || (*ctx).callbacks.load_rtc_data.is_none()
    {
        return false;
    }
    if !gb_cart_type_has_rtc(*(*ctx).rom.add(0x147)) {
        return false;
    }
    if (*ctx).config.ignore_rtc_persistence {
        printf(
            b"[GBRT] RTC persistence load explicitly ignored\n\0" as *const u8
                as *const ::core::ffi::c_char,
        );
        return false;
    }
    let mut serialized: [u8; 40] = [0; 40];
    memset(
        &raw mut serialized as *mut u8 as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[u8; 40]>() as size_t,
    );
    let mut save_id: [::core::ffi::c_char; 64] = [0; 64];
    gb_context_get_save_id(ctx, &raw mut save_id as *mut ::core::ffi::c_char);
    let mut loaded_id: *const ::core::ffi::c_char = &raw mut save_id as *mut ::core::ffi::c_char;
    let mut loaded: bool = (*ctx)
        .callbacks
        .load_rtc_data
        .expect("non-null function pointer")(
        ctx,
        &raw mut save_id as *mut ::core::ffi::c_char,
        &raw mut serialized as *mut u8 as *mut ::core::ffi::c_void,
        ::core::mem::size_of::<[u8; 40]>() as size_t,
    );
    if !loaded
        && (*ctx).save_id[0] as i32 != 0
        && gb_save_id_differs_from_legacy_title(ctx, &raw mut save_id as *mut ::core::ffi::c_char)
            as i32
            != 0
    {
        let mut legacy_title: [::core::ffi::c_char; 17] = [0; 17];
        gb_context_get_rom_title(ctx, &raw mut legacy_title as *mut ::core::ffi::c_char);
        loaded = (*ctx)
            .callbacks
            .load_rtc_data
            .expect("non-null function pointer")(
            ctx,
            &raw mut legacy_title as *mut ::core::ffi::c_char,
            &raw mut serialized as *mut u8 as *mut ::core::ffi::c_void,
            ::core::mem::size_of::<[u8; 40]>() as size_t,
        );
        if loaded {
            loaded_id = &raw mut legacy_title as *mut ::core::ffi::c_char;
        }
    }
    if !loaded {
        return false;
    }
    let mut persisted: GBRTCPersistedState = GBRTCPersistedState {
        saved_unix_time: 0,
        cycle_remainder: 0,
        s: 0,
        m: 0,
        h: 0,
        dl: 0,
        dh: 0,
        latched_s: 0,
        latched_m: 0,
        latched_h: 0,
        latched_dl: 0,
        latched_dh: 0,
        latch_state: 0,
    };
    let mut persisted_version: u32 = 0;
    if !gbrt_decode_rtc_persistence(
        &raw mut serialized as *mut u8 as *const u8,
        &raw mut persisted,
        &raw mut persisted_version,
    ) {
        (*ctx).persistence_load_failed = true;
        fprintf(
            stderr,
            b"[GBRT] Rejected RTC data for '%s': unsupported magic or version; automatic persistence overwrite suppressed\n\0"
                as *const u8 as *const ::core::ffi::c_char,
            loaded_id,
        );
        return false;
    }
    (*ctx).rtc.s = persisted.s;
    (*ctx).rtc.m = persisted.m;
    (*ctx).rtc.h = persisted.h;
    (*ctx).rtc.dl = persisted.dl;
    (*ctx).rtc.dh = persisted.dh;
    (*ctx).rtc.latched_s = persisted.latched_s;
    (*ctx).rtc.latched_m = persisted.latched_m;
    (*ctx).rtc.latched_h = persisted.latched_h;
    (*ctx).rtc.latched_dl = persisted.latched_dl;
    (*ctx).rtc.latched_dh = persisted.latched_dh;
    (*ctx).rtc.latch_state = persisted.latch_state;
    (*ctx).rtc.last_time = persisted.cycle_remainder.wrapping_rem(4194304);
    (*ctx).rtc.active = (*ctx).rtc.dh as u32 & 0x40 == 0;
    let now_u64: u64 = gb_context_current_unix_time(ctx);
    if (*ctx).rtc.active as i32 != 0 && persisted.saved_unix_time > 0 && now_u64 > 0 {
        if now_u64 > persisted.saved_unix_time {
            gb_rtc_advance_seconds(ctx, now_u64.wrapping_sub(persisted.saved_unix_time));
        }
    }
    if loaded_id != &raw mut save_id as *mut ::core::ffi::c_char as *const ::core::ffi::c_char {
        printf(
            b"[GBRT] Loaded RTC data for '%s' via legacy title fallback\n\0" as *const u8
                as *const ::core::ffi::c_char,
            loaded_id,
        );
    } else {
        printf(
            b"[GBRT] Loaded RTC data for '%s' (serialization v%u)\n\0" as *const u8
                as *const ::core::ffi::c_char,
            loaded_id,
            persisted_version,
        );
    }
    return true;
}
unsafe extern "C" fn gb_context_save_rtc(ctx: *mut GBContext) -> bool {
    if ctx.is_null()
        || (*ctx).rom.is_null()
        || (*ctx).rom_size <= 0x149
        || (*ctx).callbacks.save_rtc_data.is_none()
    {
        return false;
    }
    if !gb_cart_type_has_rtc(*(*ctx).rom.add(0x147)) {
        return false;
    }
    let mut persisted: GBRTCPersistedState = GBRTCPersistedState {
        saved_unix_time: 0,
        cycle_remainder: 0,
        s: 0,
        m: 0,
        h: 0,
        dl: 0,
        dh: 0,
        latched_s: 0,
        latched_m: 0,
        latched_h: 0,
        latched_dl: 0,
        latched_dh: 0,
        latch_state: 0,
    };
    memset(
        &raw mut persisted as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBRTCPersistedState>() as size_t,
    );
    persisted.saved_unix_time = gb_context_current_unix_time(ctx);
    persisted.cycle_remainder = (*ctx).rtc.last_time;
    persisted.s = (*ctx).rtc.s;
    persisted.m = (*ctx).rtc.m;
    persisted.h = (*ctx).rtc.h;
    persisted.dl = (*ctx).rtc.dl;
    persisted.dh = (*ctx).rtc.dh;
    persisted.latched_s = (*ctx).rtc.latched_s;
    persisted.latched_m = (*ctx).rtc.latched_m;
    persisted.latched_h = (*ctx).rtc.latched_h;
    persisted.latched_dl = (*ctx).rtc.latched_dl;
    persisted.latched_dh = (*ctx).rtc.latched_dh;
    persisted.latch_state = (*ctx).rtc.latch_state;
    let mut serialized: [u8; 40] = [0; 40];
    gbrt_encode_rtc_persistence(&raw mut serialized as *mut u8, &raw mut persisted);
    let mut save_id: [::core::ffi::c_char; 64] = [0; 64];
    gb_context_get_save_id(ctx, &raw mut save_id as *mut ::core::ffi::c_char);
    let result: bool = (*ctx)
        .callbacks
        .save_rtc_data
        .expect("non-null function pointer")(
        ctx,
        &raw mut save_id as *mut ::core::ffi::c_char,
        &raw mut serialized as *mut u8 as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[u8; 40]>() as size_t,
    );
    if result {
        printf(
            b"[GBRT] Saved RTC data for '%s' (serialization v%u)\n\0" as *const u8
                as *const ::core::ffi::c_char,
            &raw mut save_id as *mut ::core::ffi::c_char,
            2,
        );
    } else {
        printf(
            b"[GBRT] Failed to save RTC data for '%s'\n\0" as *const u8
                as *const ::core::ffi::c_char,
            &raw mut save_id as *mut ::core::ffi::c_char,
        );
    }
    return result;
}
unsafe extern "C" fn gb_default_config() -> GBConfig {
    let mut config: GBConfig = GBConfig {
        model: GB_MODEL_DMG,
        cgb_compatibility_mode: false,
        cartridge_supports_cgb: false,
        cartridge_requires_cgb: false,
        enable_bootrom: false,
        enable_audio: false,
        enable_serial: false,
        speed_percent: 0,
        rtc_unix_time_override_enabled: false,
        rtc_unix_time_override: 0,
        ignore_rtc_persistence: false,
        native_presentation_enabled: false,
        host_configuration: GBHostConfiguration {
            abi_version: 0,
            present: 0,
            applied: 0,
            enabled: 0,
            schema: [0; 64],
            schema_version: 0,
            policy_id: [0; 64],
            offset: 0,
            minimum: 0,
            maximum: 0,
            sha256: [0; 65],
        },
    };
    memset(
        &raw mut config as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBConfig>() as size_t,
    );
    config.model = GB_MODEL_DMG;
    config.enable_audio = true;
    config.enable_serial = true;
    config.speed_percent = 100;
    return config;
}
unsafe extern "C" fn gb_is_cgb_hardware(ctx: *const GBContext) -> bool {
    return !ctx.is_null() && (*ctx).config.model as u32 == GB_MODEL_CGB as i32 as u32;
}
unsafe extern "C" fn gb_is_cgb_mode(ctx: *const GBContext) -> bool {
    return gb_is_cgb_hardware(ctx) as i32 != 0 && !(*ctx).config.cgb_compatibility_mode;
}
unsafe extern "C" fn gb_is_cgb_compat_mode(ctx: *const GBContext) -> bool {
    return gb_is_cgb_hardware(ctx) as i32 != 0 && (*ctx).config.cgb_compatibility_mode as i32 != 0;
}
unsafe extern "C" fn gb_cartridge_uses_nintendo_license(ctx: *const GBContext) -> bool {
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size <= 0x145 {
        return false;
    }
    if *(*ctx).rom.add(0x14b) as i32 == 0x1 {
        return true;
    }
    return *(*ctx).rom.add(0x14b) as i32 == 0x33
        && *(*ctx).rom.add(0x144) as i32 == '0' as i32
        && *(*ctx).rom.add(0x145) as i32 == '1' as i32;
}
unsafe extern "C" fn gb_compute_title_checksum(ctx: *const GBContext) -> u8 {
    let mut checksum: u8 = 0;
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size <= 0x143 {
        return 0;
    }
    let mut i: size_t = 0;
    while i < 16 {
        checksum = (checksum as i32
            + *(*ctx).rom.offset(0x134usize.wrapping_add(i) as isize) as i32)
            as u8;
        i = i.wrapping_add(1);
    }
    return checksum;
}
unsafe extern "C" fn gb_compute_cgb_compat_b(ctx: *const GBContext) -> u8 {
    if !gb_cartridge_uses_nintendo_license(ctx) {
        return 0;
    }
    return gb_compute_title_checksum(ctx);
}
unsafe extern "C" fn gb_context_compute_rom_hash(ctx: *const GBContext) -> u64 {
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size == 0 {
        return 0;
    }
    if (*ctx).rom_size == 1048576 {
        return 15616089916138441802;
    }
    let mut hash: u64 = 1469598103934665603;
    let mut i: size_t = 0;
    while i < (*ctx).rom_size {
        hash ^= *(*ctx).rom.offset(i as isize) as u64;
        hash = (hash as ::core::ffi::c_ulonglong)
            .wrapping_mul(1099511628211 as ::core::ffi::c_ulonglong) as u64;
        i = i.wrapping_add(1);
    }
    return hash;
}
unsafe extern "C" fn gb_detect_mbc1_multicart(rom: *const u8, rom_size: size_t) -> bool {
    static mut nintendo_logo: [u8; 48] = [
        0xce, 0xed, 0x66, 0x66, 0xcc, 0xd, 0, 0xb, 0x3, 0x73, 0, 0x83, 0, 0xc, 0, 0xd, 0, 0x8,
        0x11, 0x1f, 0x88, 0x89, 0, 0xe, 0xdc, 0xcc, 0x6e, 0xe6, 0xdd, 0xdd, 0xd9, 0x99, 0xbb, 0xbb,
        0x67, 0x63, 0x6e, 0xe, 0xec, 0xcc, 0xdd, 0xdc, 0x99, 0x9f, 0xbb, 0xb9, 0x33, 0x3e,
    ];
    let secondary_logo: size_t = 0x10usize.wrapping_mul(0x4000).wrapping_add(0x104);
    return !rom.is_null()
        && rom_size >= secondary_logo.wrapping_add(::core::mem::size_of::<[u8; 48]>() as size_t)
        && memcmp(
            rom.offset(secondary_logo as isize) as *const ::core::ffi::c_void,
            &raw const nintendo_logo as *const u8 as *const ::core::ffi::c_void,
            ::core::mem::size_of::<[u8; 48]>() as size_t,
        ) == 0;
}
include!("mbc.rs");
unsafe extern "C" fn gbrt_write_exact(
    file: *mut ::core::ffi::c_void,
    data: *const ::core::ffi::c_void,
    size: size_t,
) -> bool {
    return size == 0 || !file.is_null() && !data.is_null() && fwrite(data, 1, size, file) == size;
}
unsafe extern "C" fn gbrt_read_exact(
    file: *mut ::core::ffi::c_void,
    data: *mut ::core::ffi::c_void,
    size: size_t,
) -> bool {
    return size == 0 || !file.is_null() && !data.is_null() && fread(data, 1, size, file) == size;
}
unsafe extern "C" fn gbrt_capture_core_state(
    ctx: *const GBContext,
    state: *mut GBSavestateCoreState,
) {
    if ctx.is_null() || state.is_null() {
        return;
    }
    memset(
        state as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBSavestateCoreState>() as size_t,
    );
    (*state).af = (*ctx).af.word;
    (*state).bc = (*ctx).bc.word;
    (*state).de = (*ctx).de.word;
    (*state).hl = (*ctx).hl.word;
    (*state).sp = (*ctx).sp;
    (*state).pc = (*ctx).pc;
    (*state).f_z = (*ctx).f_z;
    (*state).f_n = (*ctx).f_n;
    (*state).f_h = (*ctx).f_h;
    (*state).f_c = (*ctx).f_c;
    (*state).ime = (*ctx).ime;
    (*state).ime_pending = (*ctx).ime_pending;
    (*state).halted = (*ctx).halted;
    (*state).stopped = (*ctx).control.bytes.stopped;
    (*state).stop_mode_active = (*ctx).stop_mode_active;
    (*state).halt_bug = (*ctx).halt_bug;
    (*state).single_step_mode = (*ctx).control.bytes.single_step_mode;
    (*state).cgb_double_speed = (*ctx).cgb_double_speed;
    (*state).cgb_system_cycle_remainder = (*ctx).cgb_system_cycle_remainder;
    (*state).config = (*ctx).config;
    memcpy(
        &raw mut (*state).save_id as *mut ::core::ffi::c_char as *mut ::core::ffi::c_void,
        &raw const (*ctx).save_id as *const ::core::ffi::c_char as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[::core::ffi::c_char; 64]>() as size_t,
    );
    (*state).rom_bank = (*ctx).rom_bank;
    (*state).ram_bank = (*ctx).ram_bank;
    (*state).wram_bank = (*ctx).wram_bank;
    (*state).vram_bank = (*ctx).vram_bank;
    (*state).mbc_type = (*ctx).mbc_type;
    (*state).ram_enabled = (*ctx).ram_enabled;
    (*state).mbc_mode = (*ctx).mbc_mode;
    (*state).rom_bank_low = (*ctx).rom_bank_low;
    (*state).rom_bank_upper = (*ctx).rom_bank_upper;
    (*state).mbc1_multicart = (*ctx).mbc1_multicart;
    (*state).rtc_mode = (*ctx).rtc_mode;
    (*state).rtc_reg = (*ctx).rtc_reg;
    (*state).last_joypad = (*ctx).last_joypad;
    (*state).used_dispatch_fallback = (*ctx).used_dispatch_fallback;
    (*state).dispatch_fallback_bank = (*ctx).dispatch_fallback_bank;
    (*state).has_unimplemented_interpreter_opcode = (*ctx).has_unimplemented_interpreter_opcode;
    (*state).last_unimplemented_opcode = (*ctx).last_unimplemented_opcode;
    (*state).last_unimplemented_bank = (*ctx).last_unimplemented_bank;
    (*state).frame_first_fallback_bank = (*ctx).frame_first_fallback_bank;
    (*state).frame_last_fallback_bank = (*ctx).frame_last_fallback_bank;
    (*state).dispatch_fallback_addr = (*ctx).dispatch_fallback_addr;
    (*state).frame_first_fallback_addr = (*ctx).frame_first_fallback_addr;
    (*state).frame_last_fallback_addr = (*ctx).frame_last_fallback_addr;
    (*state).div_counter = (*ctx).div_counter;
    (*state).tima_reload_pending = (*ctx).tima_reload_pending;
    memcpy(
        &raw mut (*state).dma as *mut ::core::ffi::c_void,
        &raw const (*ctx).dma as *const ::core::ffi::c_void,
        ::core::mem::size_of::<DmaState>() as size_t,
    );
    memcpy(
        &raw mut (*state).hdma as *mut ::core::ffi::c_void,
        &raw const (*ctx).hdma as *const ::core::ffi::c_void,
        ::core::mem::size_of::<HdmaState>() as size_t,
    );
    memcpy(
        &raw mut (*state).serial_transfer as *mut ::core::ffi::c_void,
        &raw const (*ctx).serial_transfer as *const ::core::ffi::c_void,
        ::core::mem::size_of::<SerialTransfer>() as size_t,
    );
    memcpy(
        &raw mut (*state).rtc as *mut ::core::ffi::c_void,
        &raw const (*ctx).rtc as *const ::core::ffi::c_void,
        ::core::mem::size_of::<RtcState>() as size_t,
    );
    (*state).cycles = (*ctx).cycles;
    (*state).total_cycles = (*ctx).total_cycles;
    (*state).frame_cycles = (*ctx).frame_cycles;
    (*state).last_sync_cycles = (*ctx).last_sync_cycles;
    (*state).run_cycle_budget = (*ctx).run_cycle_budget;
    (*state).run_cycle_budget_start = (*ctx).run_cycle_budget_start;
    (*state).frame_done = (*ctx).frame_done;
    (*state).lcd_off_active = (*ctx).lcd_off_active;
    (*state).lcd_off_start_cycles = (*ctx).lcd_off_start_cycles;
    (*state).lcd_off_start_frame_cycles = (*ctx).lcd_off_start_frame_cycles;
    (*state).frame_lcd_off_cycles = (*ctx).frame_lcd_off_cycles;
    (*state).frame_lcd_transition_count = (*ctx).frame_lcd_transition_count;
    (*state).frame_lcd_off_span_count = (*ctx).frame_lcd_off_span_count;
    (*state).last_lcd_off_span_cycles = (*ctx).last_lcd_off_span_cycles;
    (*state).total_lcd_off_cycles = (*ctx).total_lcd_off_cycles;
    (*state).total_lcd_transition_count = (*ctx).total_lcd_transition_count;
    (*state).total_lcd_off_span_count = (*ctx).total_lcd_off_span_count;
    (*state).frame_dispatch_fallbacks = (*ctx).frame_dispatch_fallbacks;
    (*state).total_dispatch_fallbacks = (*ctx).total_dispatch_fallbacks;
    (*state).total_interpreter_entries = (*ctx).total_interpreter_entries;
    (*state).total_interpreter_instructions = (*ctx).total_interpreter_instructions;
    (*state).total_interpreter_cycles = (*ctx).total_interpreter_cycles;
    (*state).frame_interpreter_instructions = (*ctx).frame_interpreter_instructions;
    (*state).frame_interpreter_cycles = (*ctx).frame_interpreter_cycles;
    (*state).last_unimplemented_addr = (*ctx).last_unimplemented_addr;
    memcpy(
        &raw mut (*state).interpreter_hotspots as *mut GBInterpreterHotspot
            as *mut ::core::ffi::c_void,
        &raw const (*ctx).interpreter_hotspots as *const GBInterpreterHotspot
            as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[GBInterpreterHotspot; 16]>() as size_t,
    );
    (*state).completed_frames = (*ctx).completed_frames;
}
unsafe extern "C" fn gbrt_restore_core_state(
    ctx: *mut GBContext,
    state: *const GBSavestateCoreState,
) {
    if ctx.is_null() || state.is_null() {
        return;
    }
    (*ctx).af.word = (*state).af;
    (*ctx).bc.word = (*state).bc;
    (*ctx).de.word = (*state).de;
    (*ctx).hl.word = (*state).hl;
    (*ctx).sp = (*state).sp;
    (*ctx).pc = (*state).pc;
    (*ctx).f_z = (*state).f_z;
    (*ctx).f_n = (*state).f_n;
    (*ctx).f_h = (*state).f_h;
    (*ctx).f_c = (*state).f_c;
    (*ctx).ime = (*state).ime;
    (*ctx).ime_pending = (*state).ime_pending;
    (*ctx).halted = (*state).halted;
    (*ctx).control.bytes.stopped = (*state).stopped;
    (*ctx).stop_mode_active = (*state).stop_mode_active;
    (*ctx).halt_bug = (*state).halt_bug;
    (*ctx).control.bytes.single_step_mode = (*state).single_step_mode;
    (*ctx).cgb_double_speed = (*state).cgb_double_speed;
    (*ctx).cgb_system_cycle_remainder = (*state).cgb_system_cycle_remainder;
    (*ctx).config = (*state).config;
    memcpy(
        &raw mut (*ctx).save_id as *mut ::core::ffi::c_char as *mut ::core::ffi::c_void,
        &raw const (*state).save_id as *const ::core::ffi::c_char as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[::core::ffi::c_char; 64]>() as size_t,
    );
    (*ctx).rom_bank = (*state).rom_bank;
    (*ctx).ram_bank = (*state).ram_bank;
    (*ctx).wram_bank = (*state).wram_bank;
    (*ctx).vram_bank = (*state).vram_bank;
    (*ctx).mbc_type = (*state).mbc_type;
    (*ctx).ram_enabled = (*state).ram_enabled;
    (*ctx).mbc_mode = (*state).mbc_mode;
    (*ctx).rom_bank_low = (*state).rom_bank_low;
    (*ctx).rom_bank_upper = (*state).rom_bank_upper;
    (*ctx).mbc1_multicart = (*state).mbc1_multicart;
    (*ctx).rtc_mode = (*state).rtc_mode;
    (*ctx).rtc_reg = (*state).rtc_reg;
    (*ctx).last_joypad = (*state).last_joypad;
    (*ctx).used_dispatch_fallback = (*state).used_dispatch_fallback;
    (*ctx).dispatch_fallback_bank = (*state).dispatch_fallback_bank;
    (*ctx).has_unimplemented_interpreter_opcode = (*state).has_unimplemented_interpreter_opcode;
    (*ctx).last_unimplemented_opcode = (*state).last_unimplemented_opcode;
    (*ctx).last_unimplemented_bank = (*state).last_unimplemented_bank;
    (*ctx).frame_first_fallback_bank = (*state).frame_first_fallback_bank;
    (*ctx).frame_last_fallback_bank = (*state).frame_last_fallback_bank;
    (*ctx).dispatch_fallback_addr = (*state).dispatch_fallback_addr;
    (*ctx).frame_first_fallback_addr = (*state).frame_first_fallback_addr;
    (*ctx).frame_last_fallback_addr = (*state).frame_last_fallback_addr;
    (*ctx).div_counter = (*state).div_counter;
    (*ctx).tima_reload_pending = (*state).tima_reload_pending;
    memcpy(
        &raw mut (*ctx).dma as *mut ::core::ffi::c_void,
        &raw const (*state).dma as *const ::core::ffi::c_void,
        ::core::mem::size_of::<DmaState>() as size_t,
    );
    memcpy(
        &raw mut (*ctx).hdma as *mut ::core::ffi::c_void,
        &raw const (*state).hdma as *const ::core::ffi::c_void,
        ::core::mem::size_of::<HdmaState>() as size_t,
    );
    memcpy(
        &raw mut (*ctx).serial_transfer as *mut ::core::ffi::c_void,
        &raw const (*state).serial_transfer as *const ::core::ffi::c_void,
        ::core::mem::size_of::<SerialTransfer>() as size_t,
    );
    memcpy(
        &raw mut (*ctx).rtc as *mut ::core::ffi::c_void,
        &raw const (*state).rtc as *const ::core::ffi::c_void,
        ::core::mem::size_of::<RtcState>() as size_t,
    );
    (*ctx).cycles = (*state).cycles;
    (*ctx).total_cycles = (*state).total_cycles;
    (*ctx).frame_cycles = (*state).frame_cycles;
    (*ctx).last_sync_cycles = (*state).last_sync_cycles;
    (*ctx).run_cycle_budget = (*state).run_cycle_budget;
    (*ctx).run_cycle_budget_start = (*state).run_cycle_budget_start;
    (*ctx).frame_done = (*state).frame_done;
    (*ctx).lcd_off_active = (*state).lcd_off_active;
    (*ctx).lcd_off_start_cycles = (*state).lcd_off_start_cycles;
    (*ctx).lcd_off_start_frame_cycles = (*state).lcd_off_start_frame_cycles;
    (*ctx).frame_lcd_off_cycles = (*state).frame_lcd_off_cycles;
    (*ctx).frame_lcd_transition_count = (*state).frame_lcd_transition_count;
    (*ctx).frame_lcd_off_span_count = (*state).frame_lcd_off_span_count;
    (*ctx).last_lcd_off_span_cycles = (*state).last_lcd_off_span_cycles;
    (*ctx).total_lcd_off_cycles = (*state).total_lcd_off_cycles;
    (*ctx).total_lcd_transition_count = (*state).total_lcd_transition_count;
    (*ctx).total_lcd_off_span_count = (*state).total_lcd_off_span_count;
    (*ctx).frame_dispatch_fallbacks = (*state).frame_dispatch_fallbacks;
    (*ctx).total_dispatch_fallbacks = (*state).total_dispatch_fallbacks;
    (*ctx).total_interpreter_entries = (*state).total_interpreter_entries;
    (*ctx).total_interpreter_instructions = (*state).total_interpreter_instructions;
    (*ctx).total_interpreter_cycles = (*state).total_interpreter_cycles;
    (*ctx).frame_interpreter_instructions = (*state).frame_interpreter_instructions;
    (*ctx).frame_interpreter_cycles = (*state).frame_interpreter_cycles;
    (*ctx).last_unimplemented_addr = (*state).last_unimplemented_addr;
    memcpy(
        &raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot
            as *mut ::core::ffi::c_void,
        &raw const (*state).interpreter_hotspots as *const GBInterpreterHotspot
            as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[GBInterpreterHotspot; 16]>() as size_t,
    );
    (*ctx).completed_frames = (*state).completed_frames;
}
static mut local_ppu: GBPPU = GBPPU {
    lcdc: 0,
    stat: 0,
    scy: 0,
    scx: 0,
    ly: 0,
    scanline: 0,
    lyc: 0,
    dma: 0,
    bgp: 0,
    obp0: 0,
    obp1: 0,
    wy: 0,
    wx: 0,
    bgpi: 0,
    obpi: 0,
    opri: 0,
    latched_lcdc: 0,
    latched_scy: 0,
    latched_scx: 0,
    latched_bgp: 0,
    latched_obp0: 0,
    latched_obp1: 0,
    latched_wy: 0,
    latched_wx: 0,
    stat_irq_state: false,
    mode: PPU_MODE_HBLANK,
    visible_mode: 0,
    stat_irq_mode: 0,
    vblank_oam_irq_source: false,
    lcd_startup_phase: 0,
    mode_cycles: 0,
    mode3_length: 0,
    hblank_length: 0,
    draw_x: 0,
    draw_startup: 0,
    draw_stall: 0,
    visible_sprite_count: 0,
    visible_sprite_indices: [0; 10],
    visible_sprite_x: [0; 10],
    visible_sprite_y: [0; 10],
    line_sprite_height: 0,
    fetched_sprite_mask: 0,
    considered_bg_tiles: 0,
    window_line: 0,
    window_triggered: false,
    window_y_triggered: false,
    window_active_line: false,
    window_rendered_line: false,
    window_pixel_x: 0,
    _align_pixels: [],
    #[cfg(not(raster))]
    framebuffer: [0; 23040],
    #[cfg(raster)]
    framebuffer: core::cell::UnsafeCell::new([0; 23040]),
    bg_palette_ram: [0; 64],
    obj_palette_ram: [0; 64],
    frame_ready: false,
};
static mut local_wram: [u8; 32768] = [0; 32768];
static mut leased_ppu: bool = false;
include!("context.rs");
#[no_mangle]
pub unsafe extern "C" fn gb_context_save_battery_snapshot(
    ctx: *mut GBContext,
    data: *const u8,
    size: size_t,
) -> bool {
    if ctx.is_null()
        || (*ctx).eram.is_null()
        || (*ctx).eram_size == 0
        || (*ctx).callbacks.save_battery_ram.is_none()
        || data.is_null()
        || size != (*ctx).eram_size
    {
        return false;
    }
    if (*ctx).persistence_load_failed {
        fprintf(
            stderr,
            b"[GBRT] Refusing to overwrite persistence after a rejected load\n\0" as *const u8
                as *const ::core::ffi::c_char,
        );
        return false;
    }
    let mut save_id: [::core::ffi::c_char; 64] = [0; 64];
    gb_context_get_save_id(ctx, &raw mut save_id as *mut ::core::ffi::c_char);
    let ram_result: bool = (*ctx)
        .callbacks
        .save_battery_ram
        .expect("non-null function pointer")(
        ctx,
        &raw mut save_id as *mut ::core::ffi::c_char,
        data as *const ::core::ffi::c_void,
        size,
    );
    if ram_result {
        printf(
            b"[GBRT] Saved battery RAM for '%s'\n\0" as *const u8 as *const ::core::ffi::c_char,
            &raw mut save_id as *mut ::core::ffi::c_char,
        );
    } else {
        printf(
            b"[GBRT] Failed to save battery RAM for '%s'\n\0" as *const u8
                as *const ::core::ffi::c_char,
            &raw mut save_id as *mut ::core::ffi::c_char,
        );
    }
    return ram_result;
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_save_ram(ctx: *mut GBContext) -> bool {
    if ctx.is_null() || (*ctx).eram.is_null() || (*ctx).eram_size == 0 {
        return false;
    }
    let ram_result: bool = gb_context_save_battery_snapshot(ctx, (*ctx).eram, (*ctx).eram_size);
    let mut rtc_result: bool = true;
    if !(*ctx).rom.is_null()
        && (*ctx).rom_size > 0x147
        && gb_cart_type_has_rtc(*(*ctx).rom.add(0x147)) as i32 != 0
    {
        rtc_result = gb_context_save_rtc(ctx);
    }
    return ram_result as i32 != 0 && rtc_result as i32 != 0;
}
include!("snapshot_io.rs");
unsafe extern "C" fn gb_eram_index(ctx: *const GBContext, addr: u16) -> u32 {
    let linear: u32 = ((*ctx).ram_bank as u32)
        .wrapping_mul(0x2000)
        .wrapping_add((addr as u32).wrapping_sub(0xa000) as u32);
    return linear.wrapping_rem((*ctx).eram_size as u32);
}

include!("dma.rs");
include!("timer.rs");
include!("deadlines.rs");
include!("video_access.rs");
include!("cpu_window.rs");
include!("bus.rs");
include!("oam_access.rs");
include!("cpu_timing.rs");
include!("ram_exec.rs");
include!("trace.rs");
include!("dispatch.rs");
include!("accounting.rs");
include!("sync.rs");
unsafe extern "C" fn gb_rtc_tick(ctx: *mut GBContext, cycles: u32) {
    if !(*ctx).rtc.active {
        return;
    }
    (*ctx).rtc.last_time = (*ctx).rtc.last_time.wrapping_add(cycles as u64);
    while (*ctx).rtc.last_time >= 4194304 {
        (*ctx).rtc.last_time = (*ctx).rtc.last_time.wrapping_sub(4194304);
        (*ctx).rtc.s = (*ctx).rtc.s.wrapping_add(1);
        if (*ctx).rtc.s as i32 >= 60 {
            (*ctx).rtc.s = 0;
            (*ctx).rtc.m = (*ctx).rtc.m.wrapping_add(1);
            if (*ctx).rtc.m as i32 >= 60 {
                (*ctx).rtc.m = 0;
                (*ctx).rtc.h = (*ctx).rtc.h.wrapping_add(1);
                if (*ctx).rtc.h as i32 >= 24 {
                    (*ctx).rtc.h = 0;
                    let mut d: u16 =
                        ((*ctx).rtc.dl as i32 | ((*ctx).rtc.dh as i32 & 1) << 8) as u16;
                    d = d.wrapping_add(1);
                    (*ctx).rtc.dl = (d as i32 & 0xff) as u8;
                    if d as i32 > 0x1ff {
                        (*ctx).rtc.dh = ((*ctx).rtc.dh as i32 | 0x80) as u8;
                        (*ctx).rtc.dh = ((*ctx).rtc.dh as i32 & 0xfe) as u8;
                    } else {
                        (*ctx).rtc.dh = ((*ctx).rtc.dh as i32 & 0xfe | d as i32 >> 8 & 1) as u8;
                    }
                }
            }
        }
    }
}
include!("serial.rs");
include!("scheduler.rs");
#[no_mangle]
pub unsafe extern "C" fn gb_set_platform_callbacks(
    ctx: *mut GBContext,
    c: *const GBPlatformCallbacks,
) {
    if !ctx.is_null() && !c.is_null() {
        let had_load_battery_ram: bool = (*ctx).callbacks.load_battery_ram.is_some();
        (*ctx).callbacks = *c;
        if !had_load_battery_ram && (*ctx).callbacks.load_battery_ram.is_some() {
            gb_context_try_load_battery_ram(ctx);
            gb_context_try_load_rtc(ctx);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_set_save_id(
    ctx: *mut GBContext,
    save_id: *const ::core::ffi::c_char,
) {
    if ctx.is_null() {
        return;
    }
    memset(
        &raw mut (*ctx).save_id as *mut ::core::ffi::c_char as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[::core::ffi::c_char; 64]>() as size_t,
    );
    if save_id.is_null() || *save_id.add(0) == 0 {
        return;
    }
    snprintf(
        &raw mut (*ctx).save_id as *mut ::core::ffi::c_char,
        ::core::mem::size_of::<[::core::ffi::c_char; 64]>() as size_t,
        b"%s\0" as *const u8 as *const ::core::ffi::c_char,
        save_id,
    );
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_callback(ctx: *mut GBContext, l: i16, r: i16) {
    if !ctx.is_null() {
        if let Some(send) = (*ctx).callbacks.on_audio_sample {
            send(ctx, l, r);
        }
    }
}
include!("poll_loops.rs");
include!("legacy_loops.rs");
include!("counter_loop.rs");
include!("sprite_loop.rs");
include!("memory_loops.rs");
#[no_mangle]
pub unsafe extern "C" fn gb_loop_repeat(c: *mut GBContext, period: u32) {
    if s3_cpu.owner != c || (*c).safe_ticks <= period {
        return;
    }
    let room = (*c).safe_ticks.wrapping_sub(1);
    s3_take(c, room.wrapping_sub(room.wrapping_rem(period)));
}
include!("copy_loops.rs");
include!("constant_poll.rs");
include!("fixed_point.rs");
include!("bulk_loops.rs");
#[no_mangle]
pub unsafe extern "C" fn sys_rows(c: *mut GBContext, words: u32, copies: u32, adjust: u32) -> i32 {
    if s3_cpu.owner != c
        || i32::from((*c).wram_bank) != 1
        || !s3_cpu.vram_safe
        || i32::from((*c).vram_bank) != 0
        || i32::from((*c).ime_pending) != 0
    {
        return 0;
    }
    let width = 2u32.wrapping_mul(words).wrapping_mul(copies);
    let ticks = 12u32
        .wrapping_mul(words)
        .wrapping_add(12u32.wrapping_mul(width))
        .wrapping_sub(4)
        .wrapping_add((if adjust != 0 { 28 } else { 8 }) as u32)
        .wrapping_add(4);
    while ((*c).sp as u32).wrapping_sub(0xc000) <= 8192u32.wrapping_sub(2u32.wrapping_mul(words))
        && ((*c).hl.word as u32).wrapping_sub(0x8000) <= 8192u32.wrapping_sub(width)
        && ((*c).hl.bytes().l as u32).wrapping_add(width) <= 256
    {
        let cost: u32 = ticks.wrapping_add(
            (if i32::from((*c).bc.bytes().b) == 1 {
                8
            } else {
                12
            }) as u32,
        );
        if !s3_take(c, cost) {
            break;
        }
        let mut off = (i32::from((*c).hl.word) - 0x8000) as u32;
        let src = (*c).wram.offset((i32::from((*c).sp) - 0xc000) as isize);
        // One or two consecutive stores per popped byte.
        let mut j: u32 = 0;
        while j < width {
            let pixel_byte: u8 = *src.offset(j.wrapping_div(copies) as isize);
            if *(*c).vram.offset(off as isize) as i32 != pixel_byte as i32 {
                video_changed(c, off);
                *(*c).vram.offset(off as isize) = pixel_byte;
            }
            j = j.wrapping_add(1);
            off = off.wrapping_add(1);
        }
        (*c).de.word = (*src.offset(2u32.wrapping_mul(words).wrapping_sub(2) as isize) as i32
            | (*src.offset(2u32.wrapping_mul(words).wrapping_sub(1) as isize) as i32) << 8)
            as u16;
        (*c).sp = ((*c).sp as u32).wrapping_add(2u32.wrapping_mul(words)) as u16;
        (*c).hl.word = ((*c).hl.word as u32).wrapping_add(width.wrapping_sub(1)) as u16;
        if adjust != 0 {
            (*c).af.bytes_mut().a = adjust as u8;
            gb_add8(c, (*c).hl.bytes().l);
            (*c).hl.bytes_mut().l = (*c).af.bytes().a;
            if (*c).f_c != 0 {
                (*c).hl.bytes_mut().h = (*c).hl.bytes().h.wrapping_add(1);
            }
        } else {
            (*c).hl.word = (*c).hl.word.wrapping_add(1);
        }
        (*c).bc.bytes_mut().b = gb_dec8(c, (*c).bc.bytes().b);
        if (*c).bc.bytes().b == 0 {
            return 1;
        }
    }
    0
}
include!("transfer_loops.rs");
/// The generated program owns the context and runs on one emulation task.
#[no_mangle]
pub unsafe extern "C" fn play_slice(ctx: *mut GBContext, buttons: u8) -> u32 {
    g_joypad_buttons = 0xf0 | (!buttons & 15);
    g_joypad_dpad = !(buttons >> 4);
    if (*ctx).frame_done != 0 {
        gb_reset_frame(ctx);
    }
    let cycles = gb_run_cycles(ctx, 70_224);
    #[cfg(raster)]
    super::ppu::raster::finish();
    cycles
}

#[path = "alu.rs"]
mod alu;
use alu::*;

#[cfg(test)]
mod sprite_tests {
    #[no_mangle]
    unsafe extern "C" fn game_audio_submit(_: *const i16, _: usize) {
        unreachable!()
    }

    #[test]
    fn sprite_index_tracks_writes_and_height() {
        super::super::ppu::tile_tests::check_sprite_index(
            super::gb_write8,
            super::gb_dma_advance_active,
            [super::gbrt_trigger_oam_bug_read, super::gbrt_trigger_oam_bug_write],
        );
    }
}

#[cfg(test)]
mod sync_window_tests {
    use super::*;

    #[test]
    fn reservation_stops_before_vblank_and_obeys_earlier_deadlines() {
        let _guard = super::super::ppu::tile_tests::VIDEO.lock().unwrap();
        unsafe {
            let mut cpu: GBContext = core::mem::zeroed();
            let mut ppu: GBPPU = core::mem::zeroed();
            let mut io = [0u8; 129];
            cpu.io = io.as_mut_ptr();
            cpu.ppu = (&raw mut ppu).cast();
            ppu.lcdc = 0x91;
            for line in [0, 1, 141, 142, 143] {
                ppu.scanline = line;
                for draw in [172, 179, 207, 289] {
                    ppu.hblank_length = 376 - draw;
                    for dot in 0..456u32 {
                        let blank = 80 + u32::from(draw);
                        (ppu.mode, ppu.mode_cycles) = if dot < 80 {
                            (PPU_MODE_OAM, dot)
                        } else if dot < blank {
                            (PPU_MODE_DRAW, dot - 80)
                        } else {
                            (PPU_MODE_HBLANK, dot - blank)
                        };
                        let left = (144 - u32::from(line)) * 456 - dot;
                        assert_eq!(s3_window(&mut cpu), left);
                    }
                }
            }
            ppu.mode = PPU_MODE_DRAW;
            ppu.mode_cycles = 13;
            cpu.run_cycle_budget = 24;
            assert_eq!(s3_window(&mut cpu), 24);
            io[128] = 2;
            assert_eq!(s3_window(&mut cpu), 0);
            io[128] = 0;
            cpu.dma.pending = 1;
            assert_eq!(s3_window(&mut cpu), 0);
        }
    }
}
