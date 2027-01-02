include!("ppu_snapshots.rs");
use super::gbrt::{
    gbrt_log_ppu_scanline,
    gbrt_log_ppu_register_write,
    gbrt_log_stat_irq_check,
    gbrt_log_stat_irq_request,
    gbrt_note_lcd_transition,
};
use super::state::{
    GBContext, GBPPU, GB_MODEL_CGB, GB_MODEL_DMG, PPUMode, PPU_MODE_DRAW, PPU_MODE_HBLANK,
    PPU_MODE_OAM, PPU_MODE_VBLANK,
};
extern "C" {
    static mut gbrt_rgb_framebuffer_enabled: bool;
    fn gbrt_hdma_hblank(ctx: *mut GBContext);
    fn gbrt_log_oam_snapshot(ctx: *mut GBContext, reason: *const ::core::ffi::c_char);
    fn abort() -> !;
    fn memcpy(
        _: *mut ::core::ffi::c_void,
        _: *const ::core::ffi::c_void,
        _: usize,
    ) -> *mut ::core::ffi::c_void;
    fn memset(_: *mut ::core::ffi::c_void, _: i32, _: usize) -> *mut ::core::ffi::c_void;
    fn memcmp(_: *const ::core::ffi::c_void, _: *const ::core::ffi::c_void, _: usize) -> i32;
}

#[cfg(raster)]
#[path = "raster.rs"]
pub(crate) mod raster;

include!("ppu_types.rs");
include!("ppu_compat.rs");
include!("ppu_palette.rs");
include!("ppu_tracking.rs");
include!("ppu_source.rs");
include!("ppu_reset.rs");
include!("ppu_background.rs");
include!("ppu_sprites.rs");
include!("ppu_dots.rs");
include!("ppu_objects.rs");
include!("ppu_fetch.rs");
include!("ppu_scanline.rs");
include!("ppu_stat.rs");
include!("ppu_decode.rs");
include!("ppu_blit.rs");
include!("ppu_transfer.rs");
include!("ppu_overlay.rs");
include!("ppu_pixels.rs");
include!("ppu_advance.rs");
include!("ppu_overlay_run.rs");
include!("ppu_line.rs");
include!("ppu_clip.rs");
include!("ppu_tick.rs");
include!("ppu_fast_lines.rs");
include!("ppu_oam.rs");
include!("ppu_hblank.rs");
include!("ppu_vblank.rs");
include!("ppu_events.rs");
include!("ppu_registers.rs");
include!("ppu_lcd.rs");
include!("ppu_tile_tests.rs");
