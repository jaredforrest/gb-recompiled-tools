use super::state::{
    DmaState, GBConfig, GBContext, GBDispatchFallbackReason, GBDispatchFallbackSite,
    GBExecutionMode, GBHostConfiguration, GBHostConfigurationContract, GBInterpreterHotspot,
    GBJoypadState, GBPPU, GBPerformanceCounters, GBPlatformCallbacks, GBSemanticTransactionOutcome,
    GBSemanticTransactionRangeMetadata, GB_EXECUTION_INTERPRETER, GB_MODEL_CGB, GB_MODEL_DMG,
    HdmaState, PPU_MODE_DRAW, PPU_MODE_HBLANK, PPU_MODE_OAM, PPU_MODE_VBLANK, RtcState,
    SerialTransfer, GB_DISPATCH_FALLBACK_PAGE_NOT_COMPILED,
};
include!("gbrt/platform.rs");
pub type size_t = usize;
pub type FILE = ();
pub type time_t = ::core::ffi::c_longlong;
include!("gbrt/persistence_types.rs");
include!("gbrt/runtime_types.rs");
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
include!("gbrt/hotspots.rs");
include!("gbrt/video_events.rs");
include!("gbrt/titles.rs");
include!("gbrt/battery.rs");
include!("gbrt/load_clock.rs");
include!("gbrt/save_clock.rs");
include!("gbrt/cartridge.rs");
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
include!("gbrt/capture.rs");
include!("gbrt/restore.rs");
include!("gbrt/local_memory.rs");
include!("context.rs");
include!("gbrt/save_ram.rs");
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
#[cfg(video_events)]
#[path = "video_events.rs"]
pub(crate) mod video_events;
include!("commit_at.rs");
include!("cpu_window.rs");
include!("bus.rs");
#[cfg(any(div_stamp, audio_prefix))]
include!("reserved_devices.rs");
include!("oam_access.rs");
include!("cpu_timing.rs");
include!("ram_exec.rs");
include!("trace.rs");
include!("dispatch.rs");
include!("accounting.rs");
include!("sync.rs");
include!("gbrt/clock.rs");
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
include!("gbrt/rows.rs");
include!("transfer_loops.rs");
/// The generated program owns the context and runs on one emulation task.
#[no_mangle]
pub unsafe extern "C" fn play_slice(ctx: *mut GBContext, buttons: u8) -> u32 {
    #[cfg(all(deadline_jobs, row_stream, raster_worker))]
    super::ppu::raster::begin_slice();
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
use alu::{gb_add16, gb_add8, gb_and8, gb_bit, gb_cp8, gb_dec8, gb_inc8, gb_or8, gb_xor8};

include!("gbrt/tests.rs");
