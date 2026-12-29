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
