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
include!("state/context.rs");
include!("state/devices.rs");
include!("state/display.rs");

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
