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
