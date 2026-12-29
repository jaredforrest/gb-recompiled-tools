use super::{Result, ffi::*};
use std::{
    ffi::c_void,
    ops::{Deref, DerefMut},
    ptr::NonNull,
};

#[unsafe(no_mangle)]
static mut g_joypad_buttons: u8 = 255;
#[unsafe(no_mangle)]
static mut g_joypad_dpad: u8 = 255;
#[unsafe(no_mangle)]
unsafe extern "C" fn gbrt_port_detach(ctx: *mut GBContext) {
    // SAFETY: the runtime calls detach with its live context before deallocation.
    if unsafe { !(*ctx).port_state.is_null() } {
        std::process::abort();
    }
}

pub struct Machine(NonNull<GBContext>);
impl Deref for Machine {
    type Target = GBContext;
    fn deref(&self) -> &GBContext {
        // SAFETY: the context is owned until Drop.
        unsafe { self.0.as_ref() }
    }
}
impl DerefMut for Machine {
    fn deref_mut(&mut self) -> &mut GBContext {
        // SAFETY: the single-threaded runtime has no active callbacks here.
        unsafe { self.0.as_mut() }
    }
}
impl Drop for Machine {
    fn drop(&mut self) {
        // SAFETY: each unique context is destroyed once.
        unsafe {
            gb_context_destroy(self.0.as_ptr());
        }
    }
}
impl Machine {
    pub fn create() -> Result<Self> {
        // SAFETY: the generated cart exports a static default configuration.
        let mut config = unsafe {
            *cart_default_config()
                .as_ref()
                .ok_or("missing cart config")?
        };
        config.model = GBModel_GB_MODEL_DMG;
        config.enable_audio = true;
        // SAFETY: create copies its input and hands ownership to the caller.
        let context = unsafe { gb_context_create(&config) };
        let machine = Self(NonNull::new(context).ok_or("context allocation failed")?);
        // SAFETY: the returned context is initialized and exclusively owned.
        unsafe {
            cart_init(context);
        }
        Ok(machine)
    }
    pub fn prepare(&mut self, bank: u8, start: u16, a: u8, pairs: [u16; 3], f: u8) {
        self.rom_bank = bank.max(1).into();
        self.rom_bank_low = bank.max(1);
        self.pc = start;
        self.ime = 0;
        self.__bindgen_anon_1.af = u16::from_ne_bytes([f, a]);
        self.__bindgen_anon_2.bc = pairs[0];
        self.__bindgen_anon_3.de = pairs[1];
        self.__bindgen_anon_4.hl = pairs[2];
        self.f_z = u8::from(f & 128 != 0);
        self.f_n = u8::from(f & 64 != 0);
        self.f_h = u8::from(f & 32 != 0);
        self.f_c = u8::from(f & 16 != 0);
    }
    pub fn step(&mut self, mode: GBExecutionMode) -> u32 {
        // SAFETY: one synchronous step on this instance only.
        unsafe { gb_debug_step(self.0.as_ptr(), mode) }
    }
    fn registers(&self) -> [u16; 4] {
        // SAFETY: all four unions consist solely of initialized unsigned integers.
        unsafe {
            [
                self.__bindgen_anon_1.__bindgen_anon_1.a.into(),
                self.__bindgen_anon_2.bc,
                self.__bindgen_anon_3.de,
                self.__bindgen_anon_4.hl,
            ]
        }
    }
    pub fn compare(&mut self, other: &mut Self) -> Result<()> {
        // SAFETY: the two initialized devices belong to disjoint contexts.
        unsafe {
            gbrt_audio_sync(self.0.as_ptr());
            gbrt_audio_sync(other.0.as_ptr());
        }
        if self.registers() != other.registers() {
            return Err("register mismatch".into());
        }
        macro_rules! same {($($field:ident),*)=>{$(if self.$field!=other.$field{return Err(concat!("mismatch: ",stringify!($field)).into());})*}}
        same!(
            pc,
            sp,
            f_z,
            f_n,
            f_h,
            f_c,
            ime,
            rom_bank,
            div_counter,
            total_cycles,
            cycles
        );
        // SAFETY: region sizes come from the DMG runtime and its exact generated headers.
        unsafe {
            compare(self.io, other.io, 129, "IO")?;
            compare(self.wram, other.wram, 8192, "WRAM")?;
            compare(self.vram, other.vram, 8192, "VRAM")?;
            #[cfg(fusion)]
            compare(self.hram, other.hram, 127, "HRAM")?;
            compare(self.ppu, other.ppu, size_of::<GBPPU>(), "PPU")?;
            compare(self.apu, other.apu, gb_audio_state_size(), "APU")
        }
    }
}
unsafe fn compare<T>(left: *const T, right: *const T, len: usize, name: &str) -> Result<()> {
    unsafe extern "C" {
        fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> i32;
    }
    // SAFETY: the caller supplies buffers of at least len bytes, including any C padding.
    if left.is_null() || right.is_null() || unsafe { memcmp(left.cast(), right.cast(), len) } != 0 {
        return Err(format!("{name} mismatch"));
    }
    Ok(())
}
