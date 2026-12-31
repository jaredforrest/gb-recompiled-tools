use super::state::{AudioStats, GBContext, GB_MODEL_DMG};
extern "C" {
    fn gb_audio_callback(ctx: *mut GBContext, left: i16, right: i16);
    static mut g_audio_stats: AudioStats;
    #[cfg_attr(playout, link_name = "timed_audio_submit")]
    fn game_audio_submit(_: *const i16, _: usize);
    fn calloc(_: usize, _: usize) -> *mut ::core::ffi::c_void;
    fn free(_: *mut ::core::ffi::c_void);
    fn fclose(_: *mut ::core::ffi::c_void) -> i32;
    fn printf(_: *const ::core::ffi::c_char, ...) -> i32;
    fn fopen(
        _: *const ::core::ffi::c_char,
        _: *const ::core::ffi::c_char,
    ) -> *mut ::core::ffi::c_void;
    fn fwrite(
        _: *const ::core::ffi::c_void,
        _: usize,
        _: usize,
        _: *mut ::core::ffi::c_void,
    ) -> usize;
    fn memset(_: *mut ::core::ffi::c_void, _: i32, _: usize) -> *mut ::core::ffi::c_void;
    fn memcpy(
        _: *mut ::core::ffi::c_void,
        _: *const ::core::ffi::c_void,
        _: usize,
    ) -> *mut ::core::ffi::c_void;
    fn abs(_: i32) -> i32;
}
pub type FILE = ();
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBAudio {
    pub ch1: Channel1,
    pub ch2: Channel2,
    pub ch3: Channel3,
    pub ch4: Channel4,
    pub nr50: u8,
    pub nr51: u8,
    pub nr52: u8,
    pub fs_timer: u32,
    pub fs_step: i32,
    pub sample_timer: u32,
    pub sample_period: u32,
    pub sample_phase: u32,
    pub hp_prev_in_l: i32,
    pub hp_prev_in_r: i32,
    pub hp_prev_out_l: i32,
    pub hp_prev_out_r: i32,
    pub last_output_left: i16,
    pub last_output_right: i16,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Channel4 {
    pub nr41: u8,
    pub nr42: u8,
    pub nr43: u8,
    pub nr44: u8,
    pub length_counter: i32,
    pub length_enabled: bool,
    pub volume: i32,
    pub env_timer: i32,
    pub lfsr: u16,
    pub enabled: bool,
    pub accum: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Channel3 {
    pub nr30: u8,
    pub nr31: u8,
    pub nr32: u8,
    pub nr33: u8,
    pub nr34: u8,
    pub wave_ram: [u8; 16],
    pub freq: u16,
    pub length_counter: i32,
    pub length_enabled: bool,
    pub enabled: bool,
    pub wave_pos: i32,
    pub timer: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Channel2 {
    pub nr21: u8,
    pub nr22: u8,
    pub nr23: u8,
    pub nr24: u8,
    pub freq: u16,
    pub length_counter: i32,
    pub length_enabled: bool,
    pub volume: i32,
    pub env_timer: i32,
    pub enabled: bool,
    pub timer: u32,
    pub wave_pos: i32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Channel1 {
    pub nr10: u8,
    pub nr11: u8,
    pub nr12: u8,
    pub nr13: u8,
    pub nr14: u8,
    pub freq: u16,
    pub length_counter: i32,
    pub length_enabled: bool,
    pub volume: i32,
    pub env_timer: i32,
    pub enabled: bool,
    pub sweep_timer: i32,
    pub shadow_freq: u16,
    pub sweep_enabled: bool,
    pub sweep_subtracted: u8,
    pub timer: u32,
    pub wave_pos: i32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct InkRate {
    pub sum: i32,
    pub phase: u32,
    pub fill: u32,
}
#[inline]
unsafe extern "C" fn gbrt_note_audio_sample(ctx: *mut GBContext) {}
#[inline]
unsafe extern "C" fn audio_stats_sample_generated() {
    if g_audio_stats.enabled {
        g_audio_stats.samples_generated = g_audio_stats.samples_generated.wrapping_add(1);
        g_audio_stats.total_samples_generated =
            g_audio_stats.total_samples_generated.wrapping_add(1);
    }
}
include!("audio_debug.rs");
include!("audio_channels.rs");
include!("audio_frame.rs");
include!("audio_state.rs");
include!("audio_registers.rs");
include!("audio_pulses.rs");
include!("audio_wave.rs");
include!("audio_mix.rs");
include!("audio_trace.rs");
include!("audio_sink.rs");
include!("audio_block.rs");
include!("audio_noise.rs");
include!("audio_output.rs");
include!("audio_advance.rs");
include!("audio_interval.rs");
