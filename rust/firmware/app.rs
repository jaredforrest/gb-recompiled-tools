//! Firmware entry shared by the simulator and the board.
use super::{
    GBContext, GBPPU, calloc, cartridge, free, gb_context_create, gbrt_rgb_framebuffer_enabled,
    ink_sample, printf,
};
use crate::replay::Row;
use core::ffi::c_void;
#[no_mangle]
static mut g_joypad_buttons: u8 = 255;
#[no_mangle]
static mut g_joypad_dpad: u8 = 255;
#[no_mangle]
static mut ink_stderr: *mut c_void = core::ptr::null_mut();
#[no_mangle]
unsafe extern "C" fn gbrt_port_detach(c: *mut GBContext) {
    assert!((*c).port_state.is_null());
}
extern "C" {
    fn esp_clk_cpu_freq() -> i32;
    fn fdopen(fd: i32, mode: *const u8) -> *mut c_void;
    fn vTaskDelay(ticks: u32);
}
include!("route.rs");
include!("platform.rs");
#[no_mangle]
pub unsafe extern "C" fn app_main() {
    ink_stderr = fdopen(2, b"w\0".as_ptr());
    assert_eq!(esp_clk_cpu_freq(), 40_000_000);
    cartridge::rom_data = source();
    gbrt_rgb_framebuffer_enabled = false;
    let ctx = gb_context_create(cartridge::cart_default_config());
    assert!(!ctx.is_null() && !(*ctx).ppu.is_null() && !(*ctx).apu.is_null());
    cartridge::cart_init(ctx);
    assert!((*ctx).rom.cast_const() == cartridge::rom_data);
    for i in 0..12 {
        let ptr = calloc(12, core::mem::size_of::<super::super::ppu::Strip>());
        assert!(!ptr.is_null());
        super::super::ppu::strip_mem[i] = ptr;
    }
    super::super::ppu::track_video(ctx.cast());
    (*ctx).callbacks.on_audio_sample = Some(ink_sample);
    printf(
        b"DMG CPU=%d ROM=%u\n\0".as_ptr().cast(),
        esp_clk_cpu_freq(),
        cartridge::rom_size,
    );
    execute(ctx);
    printf(b"COMPLETE\n\0".as_ptr().cast());
}
