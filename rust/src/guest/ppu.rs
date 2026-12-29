use super::state::*;
extern "C" {
    static mut gbrt_rgb_framebuffer_enabled: bool;
    fn gbrt_hdma_hblank(ctx: *mut GBContext);
    fn gbrt_log_ppu_scanline(
        ctx: *mut GBContext,
        ly: u8,
        mode: u8,
        lcdc: u8,
        stat: u8,
        scx: u8,
        scy: u8,
        wx: u8,
        wy: u8,
        bgp: u8,
        obp0: u8,
        obp1: u8,
        window_line: u8,
        window_triggered: bool,
    );
    fn gbrt_log_ppu_register_write(
        ctx: *mut GBContext,
        addr: u16,
        old_value: u8,
        new_value: u8,
        ly: u8,
        mode: u8,
    );
    fn gbrt_log_oam_snapshot(ctx: *mut GBContext, reason: *const ::core::ffi::c_char);
    fn gbrt_log_stat_irq_check(
        ctx: *mut GBContext,
        reason: *const ::core::ffi::c_char,
        ly: u8,
        mode: u8,
        stat: u8,
        source_state_mask: u8,
        source_enable_mask: u8,
        active_source_mask: u8,
        previous_line_state: bool,
        current_line_state: bool,
    );
    fn gbrt_log_stat_irq_request(
        ctx: *mut GBContext,
        reason: *const ::core::ffi::c_char,
        ly: u8,
        mode: u8,
        stat: u8,
        active_source_mask: u8,
        if_before: u8,
        if_after: u8,
    );
    fn gbrt_note_lcd_transition(
        ctx: *mut GBContext,
        lcd_enabled: bool,
        old_lcdc: u8,
        new_lcdc: u8,
        ly: u8,
        mode: u8,
    );
    fn abort() -> !;
    fn memcpy(
        _: *mut ::core::ffi::c_void,
        _: *const ::core::ffi::c_void,
        _: usize,
    ) -> *mut ::core::ffi::c_void;
    fn memset(_: *mut ::core::ffi::c_void, _: i32, _: usize) -> *mut ::core::ffi::c_void;
    fn memmove(
        _: *mut ::core::ffi::c_void,
        _: *const ::core::ffi::c_void,
        _: usize,
    ) -> *mut ::core::ffi::c_void;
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
