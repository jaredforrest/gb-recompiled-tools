//! Single machine layout shared by the interpreter, generated code and devices.
//! Native Xtensa code addresses registers by byte offset. Keep the C layout
//! and low-byte-first order on both the little-endian host and the device.
#![allow(dead_code)]

#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBHostConfigurationContract {
    pub abi_version: u32,
    pub schema: *const ::core::ffi::c_char,
    pub schema_version: u32,
    pub policy_id: *const ::core::ffi::c_char,
    pub offset_minimum: i32,
    pub offset_maximum: i32,
    pub value_minimum: u32,
    pub value_maximum: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBHostConfiguration {
    pub abi_version: u32,
    pub present: u8,
    pub applied: u8,
    pub enabled: u8,
    pub schema: [::core::ffi::c_char; 64],
    pub schema_version: u32,
    pub policy_id: [::core::ffi::c_char; 64],
    pub offset: i32,
    pub minimum: u32,
    pub maximum: u32,
    pub sha256: [::core::ffi::c_char; 65],
}
pub type GBModel = u32;
pub const GB_MODEL_SGB: GBModel = 2;
pub const GB_MODEL_CGB: GBModel = 1;
pub const GB_MODEL_DMG: GBModel = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBConfig {
    pub model: GBModel,
    pub cgb_compatibility_mode: bool,
    pub cartridge_supports_cgb: bool,
    pub cartridge_requires_cgb: bool,
    pub enable_bootrom: bool,
    pub enable_audio: bool,
    pub enable_serial: bool,
    pub speed_percent: u32,
    pub rtc_unix_time_override_enabled: bool,
    pub rtc_unix_time_override: u64,
    pub ignore_rtc_persistence: bool,
    pub native_presentation_enabled: bool,
    pub host_configuration: GBHostConfiguration,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBJoypadState {
    pub dpad: u8,
    pub buttons: u8,
}
pub type GBExecutionMode = u32;
pub const GB_EXECUTION_INTERPRETER: GBExecutionMode = 1;
pub const GB_EXECUTION_GENERATED: GBExecutionMode = 0;
pub type GBDispatchFallbackReason = u32;
pub const GB_DISPATCH_FALLBACK_WRITABLE_HRAM: GBDispatchFallbackReason = 4;
pub const GB_DISPATCH_FALLBACK_PAGE_NOT_COMPILED: GBDispatchFallbackReason = 3;
pub const GB_DISPATCH_FALLBACK_BANK_NOT_COMPILED: GBDispatchFallbackReason = 2;
pub const GB_DISPATCH_FALLBACK_ADDRESS_NOT_COMPILED: GBDispatchFallbackReason = 1;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBDispatchFallbackSite {
    pub valid: u8,
    pub reason: GBDispatchFallbackReason,
    pub bank: u16,
    pub addr: u16,
    pub compiled_bank_variants: u16,
    pub entries: u64,
    pub instructions: u64,
    pub cycles: u64,
    pub first_frame: u64,
    pub last_frame: u64,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBInterpreterHotspot {
    pub valid: u8,
    pub bank: u16,
    pub addr: u16,
    pub entries: u64,
    pub instructions: u64,
    pub cycles: u64,
    pub last_frame: u64,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBPerformanceCounters {
    pub tick_commits: u64,
    pub tick_cycles: u64,
    pub generated_safepoints: u64,
    pub generated_direct_transitions: u64,
    pub generated_indirect_dispatches: u64,
    pub generated_generic_reads: u64,
    pub generated_specialized_reads: u64,
    pub generated_generic_writes: u64,
    pub generated_specialized_writes: u64,
    pub interpreter_fallbacks: u64,
    pub ppu_tick_calls: u64,
    pub ppu_dots: u64,
    pub ppu_draw_dots: u64,
    pub ppu_rendered_pixels: u64,
    pub ppu_stable_spans: u64,
    pub ppu_stable_span_dots: u64,
    pub audio_samples: u64,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBContext {
    pub af: AfRegister,
    pub bc: BcRegister,
    pub de: DeRegister,
    pub hl: HlRegister,
    pub sp: u16,
    pub pc: u16,
    pub safe_ticks: u32,
    pub f_z: u8,
    pub f_n: u8,
    pub f_h: u8,
    pub f_c: u8,
    pub ime: u8,
    pub ime_pending: u8,
    pub halted: u8,
    pub control: ExecutionControl,
    pub stop_mode_active: u8,
    pub halt_bug: u8,
    pub cgb_double_speed: u8,
    pub cgb_system_cycle_remainder: u8,
    pub dma: DmaState,
    pub hdma: HdmaState,
    pub rom_bank: u16,
    pub ram_bank: u8,
    pub wram_bank: u8,
    pub vram_bank: u8,
    pub config: GBConfig,
    pub save_id: [::core::ffi::c_char; 64],
    pub persistence_load_failed: bool,
    pub semantic_transaction_sequence: u64,
    pub semantic_transaction_outcome: GBSemanticTransactionOutcome,
    pub semantic_transaction_dirty_count: u8,
    pub semantic_transaction_dirty: [GBSemanticTransactionRangeMetadata; 16],
    pub port_state: *mut ::core::ffi::c_void,
    pub host_configuration_contract: GBHostConfigurationContract,
    pub host_configuration_path: *const ::core::ffi::c_char,
    pub mbc_type: u8,
    pub ram_enabled: u8,
    pub mbc_mode: u8,
    pub rom_bank_low: u8,
    pub rom_bank_upper: u8,
    pub mbc1_multicart: u8,
    pub rtc_mode: u8,
    pub rtc_reg: u8,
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
    pub div_counter: u16,
    pub tima_reload_pending: u8,
    pub audio_pending_cpu_cycles: u32,
    pub audio_cycles_until_event: u32,
    pub audio_pending_old_div: u16,
    pub audio_pending_system_cycle_remainder: u8,
    pub audio_pending_double_speed: u8,
    pub serial_transfer: SerialTransfer,
    pub rom: *mut u8,
    pub rom_size: usize,
    pub data_mod_state: *mut ::core::ffi::c_void,
    pub eram: *mut u8,
    pub eram_size: usize,
    pub wram: *mut u8,
    pub vram: *mut u8,
    pub oam: *mut u8,
    pub hram: *mut u8,
    pub io: *mut u8,
    pub rtc: RtcState,
    pub ppu: *mut ::core::ffi::c_void,
    pub apu: *mut ::core::ffi::c_void,
    pub timer: *mut ::core::ffi::c_void,
    pub serial: *mut ::core::ffi::c_void,
    pub joypad: *mut ::core::ffi::c_void,
    pub last_joypad: u8,
    pub used_dispatch_fallback: u8,
    pub dispatch_fallback_bank: u16,
    pub dispatch_fallback_addr: u16,
    pub frame_dispatch_fallbacks: u32,
    pub total_dispatch_fallbacks: u64,
    pub frame_first_fallback_bank: u16,
    pub frame_first_fallback_addr: u16,
    pub frame_last_fallback_bank: u16,
    pub frame_last_fallback_addr: u16,
    pub total_interpreter_entries: u64,
    pub total_interpreter_instructions: u64,
    pub total_interpreter_cycles: u64,
    pub frame_interpreter_instructions: u64,
    pub frame_interpreter_cycles: u64,
    pub has_unimplemented_interpreter_opcode: u8,
    pub last_unimplemented_opcode: u8,
    pub last_unimplemented_bank: u16,
    pub last_unimplemented_addr: u16,
    pub interpreter_hotspots: [GBInterpreterHotspot; 16],
    pub dispatch_fallback_sites: [GBDispatchFallbackSite; 256],
    pub dispatch_fallback_site_count: u16,
    pub dispatch_fallback_sites_dropped: u64,
    pub completed_frames: u64,
    pub performance_counters: GBPerformanceCounters,
    pub platform: *mut ::core::ffi::c_void,
    pub callbacks: GBPlatformCallbacks,
    pub trace_file: *mut ::core::ffi::c_void,
    pub trace_entries_enabled: bool,
    pub ppu_trace_file: *mut ::core::ffi::c_void,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBPlatformCallbacks {
    pub on_vblank: Option<unsafe extern "C" fn(*mut GBContext, *const u8) -> ()>,
    pub on_audio_sample: Option<unsafe extern "C" fn(*mut GBContext, i16, i16) -> ()>,
    pub get_joypad: Option<unsafe extern "C" fn(*mut GBContext) -> u8>,
    pub on_serial_byte: Option<unsafe extern "C" fn(*mut GBContext, u8) -> ()>,
    pub load_battery_ram: Option<
        unsafe extern "C" fn(
            *mut GBContext,
            *const ::core::ffi::c_char,
            *mut ::core::ffi::c_void,
            usize,
        ) -> bool,
    >,
    pub save_battery_ram: Option<
        unsafe extern "C" fn(
            *mut GBContext,
            *const ::core::ffi::c_char,
            *const ::core::ffi::c_void,
            usize,
        ) -> bool,
    >,
    pub load_rtc_data: Option<
        unsafe extern "C" fn(
            *mut GBContext,
            *const ::core::ffi::c_char,
            *mut ::core::ffi::c_void,
            usize,
        ) -> bool,
    >,
    pub save_rtc_data: Option<
        unsafe extern "C" fn(
            *mut GBContext,
            *const ::core::ffi::c_char,
            *const ::core::ffi::c_void,
            usize,
        ) -> bool,
    >,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct RtcState {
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
    pub last_time: u64,
    pub active: bool,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct SerialTransfer {
    pub active: u8,
    pub fast_clock: u8,
    pub cycles_remaining: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBSemanticTransactionRangeMetadata {
    pub space: u8,
    pub bank: u16,
    pub address: u16,
    pub width: u32,
}
pub type GBSemanticTransactionOutcome = u32;
pub const GB_SEMANTIC_TRANSACTION_COMMIT_FAILED: GBSemanticTransactionOutcome = 4;
pub const GB_SEMANTIC_TRANSACTION_VALIDATION_FAILED: GBSemanticTransactionOutcome = 3;
pub const GB_SEMANTIC_TRANSACTION_ABORTED: GBSemanticTransactionOutcome = 2;
pub const GB_SEMANTIC_TRANSACTION_COMMITTED: GBSemanticTransactionOutcome = 1;
pub const GB_SEMANTIC_TRANSACTION_NONE: GBSemanticTransactionOutcome = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct HdmaState {
    pub source: u16,
    pub dest: u16,
    pub blocks_remaining: u8,
    pub active: u8,
    pub hblank_mode: u8,
    pub cpu_stall_cycles: u16,
    pub processing_stall: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct DmaState {
    pub active: u8,
    pub pending: u8,
    pub source_high: u8,
    pub active_source_high: u8,
    pub progress: u8,
    pub cycles_remaining: u16,
    pub startup_delay: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union ExecutionControl {
    pub bytes: ControlBytes,
    pub stop_or_step: u16,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct ControlBytes {
    pub stopped: u8,
    pub single_step_mode: u8,
}
// A pair owns one aligned word. Byte views borrow that same storage so
// timed bus operations can keep their existing pointer to the whole word.
#[cfg(not(target_endian = "little"))]
compile_error!("The Xtensa register layout requires a little-endian target");

macro_rules! register_pair {
    ($pair:ident, $view:ident, $high:ident, $low:ident) => {
        #[derive(Clone, Copy, Default)]
        #[repr(transparent)]
        pub struct $pair {
            pub word: u16,
        }

        #[derive(Clone, Copy)]
        #[repr(C)]
        pub struct $view {
            pub $low: u8,
            pub $high: u8,
        }

        impl $pair {
            #[inline(always)]
            pub fn bytes(&self) -> &$view {
                // SAFETY: two adjacent u8s, alignment one, all bit patterns
                // valid. The borrow cannot outlive the backing word.
                unsafe { &*core::ptr::from_ref(&self.word).cast::<$view>() }
            }

            #[inline(always)]
            pub fn bytes_mut(&mut self) -> &mut $view {
                // SAFETY: same layout as above, with an exclusive borrow.
                unsafe { &mut *core::ptr::from_mut(&mut self.word).cast::<$view>() }
            }
        }
    };
}

register_pair!(AfRegister, AfBytes, a, f);
register_pair!(BcRegister, BcBytes, b, c);
register_pair!(DeRegister, DeBytes, d, e);
register_pair!(HlRegister, HlBytes, h, l);

#[cfg_attr(not(raster), derive(Copy, Clone))]
#[repr(C)]
pub struct GBPPU {
    pub lcdc: u8,
    pub stat: u8,
    pub scy: u8,
    pub scx: u8,
    pub ly: u8,
    pub scanline: u8,
    pub lyc: u8,
    pub dma: u8,
    pub bgp: u8,
    pub obp0: u8,
    pub obp1: u8,
    pub wy: u8,
    pub wx: u8,
    pub bgpi: u8,
    pub obpi: u8,
    pub opri: u8,
    pub latched_lcdc: u8,
    pub latched_scy: u8,
    pub latched_scx: u8,
    pub latched_bgp: u8,
    pub latched_obp0: u8,
    pub latched_obp1: u8,
    pub latched_wy: u8,
    pub latched_wx: u8,
    pub stat_irq_state: bool,
    pub mode: PPUMode,
    pub visible_mode: u8,
    pub stat_irq_mode: u8,
    pub vblank_oam_irq_source: bool,
    pub lcd_startup_phase: u8,
    pub mode_cycles: u32,
    pub mode3_length: u16,
    pub hblank_length: u16,
    pub draw_x: u16,
    pub draw_startup: u8,
    pub draw_stall: u8,
    pub visible_sprite_count: u8,
    pub visible_sprite_indices: [u8; 10],
    pub visible_sprite_x: [u8; 10],
    pub visible_sprite_y: [u8; 10],
    pub line_sprite_height: u8,
    pub fetched_sprite_mask: u16,
    pub considered_bg_tiles: u64,
    pub window_line: u8,
    pub window_triggered: bool,
    pub window_y_triggered: bool,
    pub window_active_line: bool,
    pub window_rendered_line: bool,
    pub window_pixel_x: u8,
    pub(super) _align_pixels: [u32; 0],
    #[cfg(not(raster))]
    pub framebuffer: [u8; 23040],
    // Shared PPU references may coexist with the raster task writing
    // disjoint, completed rows. Keep the original Xtensa ABI.
    #[cfg(raster)]
    pub framebuffer: core::cell::UnsafeCell<[u8; 23040]>,
    pub bg_palette_ram: [u8; 64],
    pub obj_palette_ram: [u8; 64],
    pub frame_ready: bool,
}
pub type PPUMode = u32;
pub const PPU_MODE_DRAW: PPUMode = 3;
pub const PPU_MODE_OAM: PPUMode = 2;
pub const PPU_MODE_VBLANK: PPUMode = 1;
pub const PPU_MODE_HBLANK: PPUMode = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct AudioStats {
    pub samples_generated: u32,
    pub samples_queued: u32,
    pub samples_dropped: u32,
    pub buffer_fill_samples: u32,
    pub buffer_capacity_samples: u32,
    pub buffer_high_water_samples: u32,
    pub buffer_latency_ms: f32,
    pub device_sample_rate: u32,
    pub last_reset_time_ms: u64,
    pub sample_rate_actual: f32,
    pub last_samples_generated: u32,
    pub last_samples_queued: u32,
    pub last_samples_dropped: u32,
    pub last_buffer_underruns: u32,
    pub total_samples_generated: u64,
    pub total_samples_queued: u64,
    pub total_samples_dropped: u64,
    pub total_buffer_underruns: u64,
    pub enabled: bool,
    pub log_to_console: bool,
}

// Offsets consumed directly by the generated Xtensa register/memory paths.
#[cfg(target_arch = "xtensa")]
const _: () = {
    use core::mem::{offset_of, size_of};
    assert!(size_of::<GBContext>() == 16112);
    assert!(size_of::<GBPPU>() == 23280);
    assert!(offset_of!(GBPPU, framebuffer) == 104);
    assert!(offset_of!(GBContext, af) + offset_of!(AfBytes, a) == 1);
    assert!(offset_of!(GBContext, bc.word) == 2);
    assert!(offset_of!(GBContext, de.word) == 4);
    assert!(offset_of!(GBContext, hl.word) == 6);
    assert!(offset_of!(GBContext, pc) == 10);
    assert!(offset_of!(GBContext, safe_ticks) == 12);
    assert!(offset_of!(GBContext, f_z) == 16);
    assert!(offset_of!(GBContext, sp) == 8);
    assert!(offset_of!(GBContext, f_n) == 17);
    assert!(offset_of!(GBContext, f_h) == 18);
    assert!(offset_of!(GBContext, f_c) == 19);
    assert!(offset_of!(GBContext, wram) == 780);
    assert!(offset_of!(GBContext, hram) == 792);
};

impl GBContext {
    // POP AF and reset restore the lazy flag bytes. Reading the F view is
    // valid for every initialized AF word, including nonzero low bits.
    #[inline]
    pub fn unpack_flags(&mut self) {
        let f = self.af.bytes().f;
        self.f_z = (f >> 7) & 1;
        self.f_n = (f >> 6) & 1;
        self.f_h = (f >> 5) & 1;
        self.f_c = (f >> 4) & 1;
    }

    // Interpreter flags accept any nonzero byte. Compiled paths already
    // maintain normalized bits and can use their direct shifts.
    #[inline]
    pub fn pack_interpreter_flags(&mut self) {
        // Accumulate one mask at a time to keep register pressure low on Xtensa.
        self.af.bytes_mut().f = (if self.f_z != 0 { 0x80 } else { 0 })
            | (if self.f_n != 0 { 0x40 } else { 0 })
            | (if self.f_h != 0 { 0x20 } else { 0 })
            | (if self.f_c != 0 { 0x10 } else { 0 });
    }
}
