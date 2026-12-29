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
    fn memcmp(_: *const ::core::ffi::c_void, _: *const ::core::ffi::c_void, _: usize) -> i32;
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct OAMEntry {
    pub y: u8,
    pub x: u8,
    pub tile: u8,
    pub flags: u8,
}
pub const LCD_STARTUP_NONE: LcdStartupPhase = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct TileBand {
    pub vram: *const u8,
    pub key: u32,
    pub tile: [*const u8; 21],
}
pub const LCD_STARTUP_HBLANK: LcdStartupPhase = 3;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct LineResult {
    pub key: LineKey,
    pub tiles: u64,
    pub dots: u16,
    pub mask: u16,
    pub window_x: u8,
    pub window: bool,
    pub partial: bool,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct LineKey {
    pub lcdc: u8,
    pub scx: u8,
    pub wx: u8,
    pub wy_trigger: u8,
    pub bgp: u8,
    pub obp0: u8,
    pub obp1: u8,
    pub count: u8,
    pub data: [u16; 22],
    pub obj: [[u8; 4]; 10],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct LineObjects {
    pub count: [u8; 144],
    pub slot: [[u8; 10]; 144],
    pub oam: [u8; 160],
    pub height: u8,
    pub active: bool,
}
pub const LCD_STARTUP_DRAW: LcdStartupPhase = 2;
pub const LCD_STARTUP_MODE0: LcdStartupPhase = 1;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct DotBackgroundPixel {
    pub raw_color: u8,
    pub palette: u8,
    pub priority: bool,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct DotObjectPixel {
    pub present: bool,
    pub raw_color: u8,
    pub palette: u8,
    pub behind_bg: bool,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct DmgTileRow {
    pub key: u32,
    pub shades: [u8; 8],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct PaletteEntry {
    pub palette: u32,
    pub shades: [u8; 4],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Strip {
    pub tag: u32,
    pub words: [u16; 22],
    pub shades: [u8; 184],
    pub start: u32,
}
pub type Word = u32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Quartet {
    pub shades: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct SolidLine {
    pub valid: u32,
    pub shades: [u8; 160],
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct ScanlineSprite {
    pub oam_index: i32,
    pub screen_x: i32,
    pub x_pos: u8,
    pub flags: u8,
    pub palette: u8,
    pub behind_bg: bool,
    pub lo: u8,
    pub hi: u8,
}
pub type LcdStartupPhase = u32;
#[inline]
unsafe extern "C" fn gbrt_note_ppu_tick(ctx: *mut GBContext, dots: u32) {}
#[inline]
unsafe extern "C" fn gbrt_note_ppu_draw_dot(ctx: *mut GBContext, rendered_pixel: bool) {}
#[inline]
unsafe extern "C" fn dbg_dump_framebuffer(fb: *const u8, width: i32) {}
#[inline]
unsafe extern "C" fn dbg_has_nonzero_pixels(fb: *const u8, size: i32) -> bool {
    let mut i: i32 = 0;
    while i < size {
        if *fb.offset(i as isize) as i32 != 0 {
            return true;
        }
        i += 1;
    }
    return false;
}
static mut dmg_palette_rgb555: [u16; 4] = [0x67dc, 0x32ee, 0x2a66, 0x841];
static mut compat_title_checksums: [u8; 94] = [
    0, 0x88, 0x16, 0x36, 0xd1, 0xdb, 0xf2, 0x3c, 0x8c, 0x92, 0x3d, 0x5c, 0x58, 0xc9, 0x3e, 0x70,
    0x1d, 0x59, 0x69, 0x19, 0x35, 0xa8, 0x14, 0xaa, 0x75, 0x95, 0x99, 0x34, 0x6f, 0x15, 0xff, 0x97,
    0x4b, 0x90, 0x17, 0x10, 0x39, 0xf7, 0xf6, 0xa2, 0x49, 0x4e, 0x43, 0x68, 0xe0, 0x8b, 0xf0, 0xce,
    0xc, 0x29, 0xe8, 0xb7, 0x86, 0x9a, 0x52, 0x1, 0x9d, 0x71, 0x9c, 0xbd, 0x5d, 0x6d, 0x67, 0x3f,
    0x6b, 0xb3, 0x46, 0x28, 0xa5, 0xc6, 0xd3, 0x27, 0x61, 0x18, 0x66, 0x6a, 0xbf, 0xd, 0xf4, 0xb3,
    0x46, 0x28, 0xa5, 0xc6, 0xd3, 0x27, 0x61, 0x18, 0x66, 0x6a, 0xbf, 0xd, 0xf4, 0xb3,
];
static mut compat_palette_per_checksum: [u8; 94] = [
    0, 4, 5, 35, 34, 3, 31, 15, 10, 5, 19, 36, 135, 37, 30, 44, 21, 32, 31, 20, 5, 33, 13, 14, 5,
    29, 5, 18, 9, 3, 2, 26, 25, 25, 41, 42, 26, 45, 42, 45, 36, 38, 154, 42, 30, 41, 34, 34, 5, 42,
    6, 5, 33, 25, 42, 42, 40, 2, 16, 25, 42, 42, 5, 0, 39, 36, 22, 25, 6, 32, 12, 36, 11, 39, 18,
    39, 24, 31, 50, 17, 46, 6, 27, 0, 47, 41, 41, 0, 0, 19, 34, 23, 18, 29,
];
static mut compat_dup_fourth_letters: [::core::ffi::c_char; 30] = unsafe {
    ::core::mem::transmute::<[u8; 30], [::core::ffi::c_char; 30]>(
        *b"BEFAARBEKEK R-URAR INAILICE R\0",
    )
};
static mut compat_first_duplicate_index: usize = 65;
static mut compat_palette_combo_offsets: [u8; 165] = [
    16, 16, 116, 72, 72, 72, 80, 80, 80, 96, 96, 96, 36, 36, 36, 0, 0, 0, 108, 108, 108, 20, 20,
    20, 48, 48, 48, 104, 104, 104, 64, 32, 32, 16, 112, 112, 16, 8, 8, 12, 16, 16, 16, 116, 116,
    112, 16, 112, 8, 68, 8, 64, 64, 32, 16, 16, 28, 16, 16, 72, 16, 16, 80, 76, 76, 36, 15, 15, 44,
    68, 68, 8, 16, 16, 8, 16, 16, 12, 112, 112, 0, 12, 12, 0, 0, 0, 4, 72, 88, 72, 80, 88, 80, 96,
    88, 96, 64, 88, 32, 68, 16, 52, 111, 0, 56, 111, 16, 60, 76, 91, 36, 64, 112, 40, 16, 92, 112,
    68, 88, 8, 16, 0, 8, 16, 112, 12, 112, 12, 0, 12, 112, 16, 84, 112, 16, 12, 112, 0, 100, 12,
    112, 0, 112, 32, 16, 12, 112, 112, 12, 24, 16, 112, 116, 120, 120, 120, 124, 124, 124, 112, 16,
    4, 0, 0, 8,
];
static mut compat_palette_words: [u16; 128] = [
    0x7fff, 0x32bf, 0xd0, 0, 0x639f, 0x4279, 0x15b0, 0x4cb, 0x7fff, 0x6e31, 0x454a, 0, 0x7fff,
    0x1bef, 0x200, 0, 0x7fff, 0x421f, 0x1cf2, 0, 0x7fff, 0x5294, 0x294a, 0, 0x7fff, 0x3ff, 0x12f,
    0, 0x7fff, 0x3ef, 0x1d6, 0, 0x7fff, 0x42b5, 0x3dc8, 0, 0x7e74, 0x3ff, 0x180, 0, 0x67ff, 0x77ac,
    0x1a13, 0x2d6b, 0x7ed6, 0x4bff, 0x2175, 0, 0x53ff, 0x4a5f, 0x7e52, 0, 0x4fff, 0x7ed2, 0x3a4c,
    0x1ce0, 0x3ed, 0x7fff, 0x255f, 0, 0x36a, 0x21f, 0x3ff, 0x7fff, 0x7fff, 0x1df, 0x112, 0, 0x231f,
    0x35f, 0xf2, 0x9, 0x7fff, 0x3ea, 0x11f, 0, 0x299f, 0x1a, 0xc, 0, 0x7fff, 0x27f, 0x1f, 0,
    0x7fff, 0x3e0, 0x206, 0x120, 0x7fff, 0x7eeb, 0x1f, 0x7c00, 0x7fff, 0x3fff, 0x7e00, 0x1f,
    0x7fff, 0x3ff, 0x1f, 0, 0x3ff, 0x1f, 0xc, 0, 0x7fff, 0x33f, 0x193, 0, 0, 0x4200, 0x37f, 0x7fff,
    0x7fff, 0x7e8c, 0x7c00, 0, 0x7fff, 0x1bef, 0x6180, 0, 0x7fff, 0x7fea, 0x7d5f, 0, 0x4778,
    0x3290, 0x1d87, 0x861,
];
unsafe extern "C" fn ppu_is_cgb_mode(ctx: *const GBContext) -> bool {
    return !ctx.is_null()
        && (*ctx).config.model == GB_MODEL_CGB
        && !(*ctx).config.cgb_compatibility_mode;
}
unsafe extern "C" fn ppu_is_cgb_compat_mode(ctx: *const GBContext) -> bool {
    return !ctx.is_null()
        && (*ctx).config.model == GB_MODEL_CGB
        && (*ctx).config.cgb_compatibility_mode as i32 != 0;
}
unsafe extern "C" fn ppu_is_cgb_hardware(ctx: *const GBContext) -> bool {
    return !ctx.is_null() && (*ctx).config.model == GB_MODEL_CGB;
}
unsafe extern "C" fn rgb555_to_rgba(color: u16) -> u32 {
    let r: u8 = ((color as i32 >> 0 & 0x1f) * 255 / 31) as u8;
    let g: u8 = ((color as i32 >> 5 & 0x1f) * 255 / 31) as u8;
    let b: u8 = ((color as i32 >> 10 & 0x1f) * 255 / 31) as u8;
    return 0xff000000u32 | (r as u32) << 16 | (g as u32) << 8 | b as u32;
}
fn apply_palette(color: u8, palette: u8) -> u8 {
    return (palette as i32 >> color as i32 * 2 & 0x3) as u8;
}
unsafe extern "C" fn vram_read_bank(ctx: *const GBContext, bank: u8, addr: u16) -> u8 {
    if ctx.is_null() || (*ctx).vram.is_null() || (addr as i32) < 0x8000 || addr as i32 > 0x9fff {
        return 0xff;
    }
    return *(*ctx)
        .vram
        .offset((bank as i32 * 0x2000 + (addr as i32 - 0x8000)) as isize);
}
fn get_tile_data_addr(lcdc: u8, tile_idx: u8, is_obj: bool) -> u16 {
    if is_obj as i32 != 0 || lcdc as i32 & 0x10 != 0 {
        return (0x8000 + tile_idx as i32 * 16) as u16;
    }
    return (0x9000 + tile_idx as i8 as i32 * 16) as u16;
}
fn get_bg_tilemap_addr(lcdc: u8) -> u16 {
    return (if lcdc as i32 & 0x8 != 0 {
        0x9c00
    } else {
        0x9800
    }) as u16;
}
fn get_window_tilemap_addr(lcdc: u8) -> u16 {
    return (if lcdc as i32 & 0x40 != 0 {
        0x9c00
    } else {
        0x9800
    }) as u16;
}
unsafe extern "C" fn compat_license_is_nintendo(ctx: *const GBContext) -> bool {
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size <= 0x145 {
        return false;
    }
    if *(*ctx).rom.add(0x14b) as i32 == 0x1 {
        return true;
    }
    return *(*ctx).rom.add(0x14b) as i32 == 0x33
        && *(*ctx).rom.add(0x144) as i32 == '0' as i32
        && *(*ctx).rom.add(0x145) as i32 == '1' as i32;
}
unsafe extern "C" fn compat_title_checksum(ctx: *const GBContext) -> u8 {
    let mut checksum: u8 = 0;
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size <= 0x143 {
        return 0;
    }
    let mut i: usize = 0;
    while i < 16 {
        checksum = (checksum as i32
            + *(*ctx).rom.offset(0x134usize.wrapping_add(i) as isize) as i32)
            as u8;
        i = i.wrapping_add(1);
    }
    return checksum;
}
unsafe extern "C" fn compat_palette_index(ctx: *const GBContext) -> u8 {
    if !compat_license_is_nintendo(ctx) {
        return 0;
    }
    let checksum = compat_title_checksum(ctx);
    for i in 0..94 {
        if compat_title_checksums[i] != checksum {
            continue;
        }
        if i >= compat_first_duplicate_index {
            let fourth = if !ctx.is_null() && !(*ctx).rom.is_null() && (*ctx).rom_size > 0x137 {
                *(*ctx).rom.add(0x137)
            } else {
                0
            };
            if fourth as core::ffi::c_char
                != compat_dup_fourth_letters[i - compat_first_duplicate_index]
            {
                continue;
            }
        }
        return compat_palette_per_checksum[i];
    }
    0
}
unsafe extern "C" fn compat_copy_palette_bytes(dst: *mut u8, word_offset: u8) {
    let mut i: usize = 0;
    while i < 4 {
        let palette_rgb555: u16 = compat_palette_words[usize::from(word_offset) + i];
        *dst.offset(i.wrapping_mul(2) as isize) = (palette_rgb555 as i32 & 0xff) as u8;
        *dst.offset(i.wrapping_mul(2).wrapping_add(1) as isize) =
            (palette_rgb555 as i32 >> 8) as u8;
        i = i.wrapping_add(1);
    }
}
unsafe extern "C" fn ppu_fill_palette_ram(palette_ram: *mut u8, color: u16) {
    let mut palette: usize = 0;
    while palette < 8 {
        let mut entry: usize = 0;
        while entry < 4 {
            let index: usize = palette.wrapping_mul(8).wrapping_add(entry.wrapping_mul(2));
            *palette_ram.offset(index as isize) = (color as i32 & 0xff) as u8;
            *palette_ram.offset(index.wrapping_add(1) as isize) = (color as i32 >> 8) as u8;
            entry = entry.wrapping_add(1);
        }
        palette = palette.wrapping_add(1);
    }
}
unsafe extern "C" fn ppu_load_compatibility_palettes(ppu: *mut GBPPU, ctx: *const GBContext) {
    let palette_index: u8 = (compat_palette_index(ctx) as i32 & 0x7f) as u8;
    let combo_index: usize = (palette_index as usize).wrapping_mul(3);
    memset(
        &raw mut (*ppu).bg_palette_ram as *mut u8 as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[u8; 64]>() as usize,
    );
    memset(
        &raw mut (*ppu).obj_palette_ram as *mut u8 as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[u8; 64]>() as usize,
    );
    compat_copy_palette_bytes(
        (&raw mut (*ppu).obj_palette_ram as *mut u8).add(0) as *mut u8,
        compat_palette_combo_offsets[combo_index.wrapping_add(0) as usize],
    );
    compat_copy_palette_bytes(
        (&raw mut (*ppu).obj_palette_ram as *mut u8).add(8) as *mut u8,
        compat_palette_combo_offsets[combo_index.wrapping_add(1) as usize],
    );
    compat_copy_palette_bytes(
        (&raw mut (*ppu).bg_palette_ram as *mut u8).add(0) as *mut u8,
        compat_palette_combo_offsets[combo_index.wrapping_add(2) as usize],
    );
}
unsafe extern "C" fn latch_scanline_registers(ppu: *mut GBPPU) {
    (*ppu).latched_lcdc = (*ppu).lcdc;
    (*ppu).latched_scy = (*ppu).scy;
    (*ppu).latched_scx = (*ppu).scx;
    (*ppu).latched_bgp = (*ppu).bgp;
    (*ppu).latched_obp0 = (*ppu).obp0;
    (*ppu).latched_obp1 = (*ppu).obp1;
    (*ppu).latched_wy = (*ppu).wy;
    (*ppu).latched_wx = (*ppu).wx;
}
static mut saved_lines: [LineResult; 144] = [LineResult {
    key: LineKey {
        lcdc: 0,
        scx: 0,
        wx: 0,
        wy_trigger: 0,
        bgp: 0,
        obp0: 0,
        obp1: 0,
        count: 0,
        data: [0; 22],
        obj: [[0; 4]; 10],
    },
    tiles: 0,
    dots: 0,
    mask: 0,
    window_x: 0,
    window: false,
    partial: false,
}; 144];
static mut line_owner: *const GBPPU = ::core::ptr::null::<GBPPU>();
static mut tracked_video: *const GBContext = ::core::ptr::null::<GBContext>();
static mut band_owner: *const u8 = ::core::ptr::null::<u8>();
static mut tile_band: TileBand = TileBand {
    vram: ::core::ptr::null::<u8>(),
    key: 0,
    tile: [::core::ptr::null::<u8>(); 21],
};
static mut clean: [u32; 5] = [0; 5];
static mut subscribers: [[u32; 5]; 448] = [[0; 5]; 448];
static mut line_scy: [u8; 144] = [0; 144];
static mut line_win: [u8; 144] = [0; 144];
#[no_mangle]
pub static mut ink_changed: [u32; 5] = [0; 5];
#[no_mangle]
pub static mut ink_stale: [[u32; 5]; 3] = [[0; 5]; 3];
#[inline]
unsafe extern "C" fn ink_dirty(y: u32) {
    if y < 144 {
        ink_changed[(y >> 5) as usize] =
            (ink_changed[(y >> 5) as usize] as u32 | (1) << (y & 31)) as u32;
    }
}
unsafe extern "C" fn ink_refresh() {
    memset(
        &raw mut ink_changed as *mut u32 as *mut ::core::ffi::c_void,
        255,
        ::core::mem::size_of::<[u32; 5]>() as usize,
    );
    ink_changed[4] = 65535;
}
#[no_mangle]
pub unsafe extern "C" fn track_video(c: *const GBContext) {
    invalidate_objects();
    ink_refresh();
    tile_band.vram = ::core::ptr::null::<u8>();
    band_owner = if !c.is_null() {
        (*c).vram
    } else {
        ::core::ptr::null_mut::<u8>()
    };
    tracked_video = c;
    memset(
        &raw mut clean as *mut u32 as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[u32; 5]>() as usize,
    );
    memset(
        &raw mut subscribers as *mut [u32; 5] as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[[u32; 5]; 448]>() as usize,
    );
}
#[no_mangle]
pub unsafe extern "C" fn video_changed(c: *const GBContext, off: u32) {
    if c != tracked_video {
        return;
    }
    tile_band.vram = ::core::ptr::null::<u8>();
    if off >= 8192 {
        memset(
            &raw mut clean as *mut u32 as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[u32; 5]>() as usize,
        );
        return;
    }
    let id: u32 = if off < 6144 {
        off >> 4
    } else {
        384u32.wrapping_add(off.wrapping_sub(6144) >> 5)
    };
    let mask: *mut u32 =
        &raw mut *(&raw mut subscribers as *mut [u32; 5]).offset(id as isize) as *mut u32;
    let mut i: i32 = 0;
    while i < 5 {
        clean[i as usize] &= !*mask.offset(i as isize);
        *mask.offset(i as isize) = 0;
        i += 1;
    }
}
#[rustfmt::skip]
#[inline]
unsafe extern "C" fn subscribe(id: u32, line: u32) {
    subscribers[id as usize][(line >> 5 as ::core::ffi::c_int) as usize] = (subscribers[id
        as usize][(line >> 5 as ::core::ffi::c_int) as usize] as ::core::ffi::c_uint
        | (1 as ::core::ffi::c_uint) << (line & 31 as ::core::ffi::c_uint)) as u32;
}
#[no_mangle]
pub unsafe extern "C" fn s3_invalidate_lines() {
    #[cfg(raster)]
    raster::finish();
    invalidate_objects();
    ink_refresh();
    tile_band.vram = ::core::ptr::null::<u8>();
    line_owner = ::core::ptr::null::<GBPPU>();
    memset(
        &raw mut clean as *mut u32 as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[u32; 5]>() as usize,
    );
}
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe extern "C" fn source_words(
    dst: *mut u16,
    v: *const u8,
    lcdc: u8,
    mut map: u32,
    x: u32,
    y: u32,
    pixels: u32,
    line: u32,
) -> u32 {
    if pixels == 0 {
        return 0;
    }
    let n: u32 = if pixels == 160 {
        21
    } else {
        (x & 7).wrapping_add(pixels).wrapping_add(7) >> 3
    };
    map = map.wrapping_sub(0x8000).wrapping_add((y & 248) << 2);
    if n == 21 && !band_owner.is_null() && band_owner == v && line < 144
        && v.cast::<u16>().is_aligned()
    {
        let column: u32 = x >> 3 & 31;
        let tile_mode: u32 = (lcdc as i32 & 0x10 != 0) as i32 as u32;
        let key: u32 = map << 11 | tile_mode << 10 | (line >> 3) << 5 | column;
        if tile_band.vram != v || tile_band.key != key {
            let word: u32 = line >> 5;
            let mask: u32 = (255) << (line & 24);
            subscribers[384u32.wrapping_add(map.wrapping_sub(6144) >> 5) as usize][word as usize] =
                (subscribers[384u32.wrapping_add(map.wrapping_sub(6144) >> 5) as usize]
                    [word as usize] as u32
                    | mask) as u32;
            let mut i: u32 = 0;
            while i < 21 {
                let mut id: u32 =
                    *v.offset(map.wrapping_add(column.wrapping_add(i) & 31) as isize) as u32;
                if tile_mode == 0 && id < 128 {
                    id = id.wrapping_add(256);
                }
                subscribers[id as usize][word as usize] =
                    (subscribers[id as usize][word as usize] as u32 | mask) as u32;
                tile_band.tile[i as usize] = v.offset(16u32.wrapping_mul(id) as isize);
                i = i.wrapping_add(1);
            }
            tile_band.key = key;
            tile_band.vram = v;
        }
        // VRAM tiles start at multiples of 16. Each row is two
        // consecutive bitplanes, so one aligned load preserves both.
        // Unaligned guest buffers use the byte path below.
        let row = (y & 7) as usize;
        for i in 0..21 {
            let planes = tile_band.tile[i].cast::<u16>().add(row).read();
            dst.add(i).write(u16::from_le(planes));
        }
        return n;
    }
    subscribe(384u32.wrapping_add(map.wrapping_sub(6144) >> 5), line);
    let mut base: u32 = 2u32.wrapping_mul(y & 7);
    let flip: u32 = (if lcdc as i32 & 0x10 != 0 { 0 } else { 128 }) as u32;
    base = base.wrapping_add(flip.wrapping_mul(16));
    let mut i_1: u32 = 0;
    while i_1 < n {
        let t: u32 =
            *v.offset(map.wrapping_add((x >> 3).wrapping_add(i_1) & 31) as isize) as u32 ^ flip;
        subscribe((base >> 4).wrapping_add(t), line);
        let bits_0: *const u8 = v
            .offset(base as isize)
            .offset(16u32.wrapping_mul(t) as isize);
        *dst.offset(i_1 as isize) = (*bits_0.add(0) as i32 | (*bits_0.add(1) as i32) << 8) as u16;
        i_1 = i_1.wrapping_add(1);
    }
    return n;
}
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe extern "C" fn describe_line(key: *mut LineKey, p: *const GBPPU, c: *const GBContext) {
    *key = LineKey {
        lcdc: (*p).lcdc,
        scx: (*p).scx,
        wx: (*p).wx,
        wy_trigger: (*p).window_y_triggered as u8,
        bgp: (*p).bgp,
        obp0: (*p).obp0,
        obp1: (*p).obp1,
        count: (*p).visible_sprite_count,
        data: [0; 22],
        obj: [[0; 4]; 10],
    };
    if (*p).lcdc as i32 & 0x1 != 0 {
        let mut cut: u32 = 160;
        if (*p).lcdc as i32 & 0x20 != 0
            && (*p).window_y_triggered as i32 != 0
            && (*p).wx as i32 <= 166
        {
            cut = (if ((*p).wx as i32) < 7 {
                0
            } else {
                (*p).wx as i32 - 7
            }) as u32;
        }
        let n: u32 = source_words(
            &raw mut (*key).data as *mut u16,
            (*c).vram,
            (*p).lcdc,
            get_bg_tilemap_addr((*p).lcdc) as u32,
            (*p).scx as u32,
            ((*p).ly as i32 + (*p).scy as i32) as u32,
            cut,
            (*p).ly as u32,
        );
        if cut < 160 {
            source_words(
                (&raw mut (*key).data as *mut u16).offset(n as isize),
                (*c).vram,
                (*p).lcdc,
                get_window_tilemap_addr((*p).lcdc) as u32,
                (if ((*p).wx as i32) < 7 {
                    7 - (*p).wx as i32
                } else {
                    0
                }) as u32,
                (*p).window_line as u32,
                160u32.wrapping_sub(cut),
                (*p).ly as u32,
            );
        }
    }
}
unsafe extern "C" fn describe_objects(key: *mut LineKey, p: *const GBPPU, c: *const GBContext) {
    let mut i: u32 = 0;
    while i < (*p).visible_sprite_count as u32 {
        #[rustfmt::skip]
        let off = (4
            * (*p).visible_sprite_indices[i as usize] as i32) as u32;
        let mut tile: u32 = *(*c).oam.offset(off.wrapping_add(2) as isize) as u32;
        let flags: u32 = *(*c).oam.offset(off.wrapping_add(3) as isize) as u32;
        let mut line: u32 = ((*p).ly as i32 + 16 - (*p).visible_sprite_y[i as usize] as i32) as u32;
        if (*p).line_sprite_height as i32 == 16 {
            tile &= 254;
        }
        if flags & 0x40 != 0 {
            line = (((*p).line_sprite_height as i32 - 1) as u32).wrapping_sub(line);
        }
        let addr: u32 = 16u32
            .wrapping_mul(tile)
            .wrapping_add(2u32.wrapping_mul(line));
        (*key).obj[i as usize][0] = (*p).visible_sprite_x[i as usize];
        (*key).obj[i as usize][1] = flags as u8;
        (*key).obj[i as usize][2] = *(*c).vram.offset(addr as isize);
        (*key).obj[i as usize][3] = *(*c).vram.offset(addr.wrapping_add(1) as isize);
        i = i.wrapping_add(1);
    }
}
#[no_mangle]
pub unsafe extern "C" fn ppu_init(ppu: *mut GBPPU) {
    ink_refresh();
    memset(
        ppu as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBPPU>() as usize,
    );
    ppu_reset(ppu, ::core::ptr::null::<GBContext>());
}
#[no_mangle]
pub unsafe extern "C" fn ppu_reset(ppu: *mut GBPPU, ctx: *const GBContext) {
    s3_invalidate_lines();
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    let cgb_compat_mode: bool = ppu_is_cgb_compat_mode(ctx);
    let default_color: u16 = (if cgb_mode as i32 != 0 {
        0x7fff
    } else {
        dmg_palette_rgb555[0] as i32
    }) as u16;
    memset(
        &raw mut (*ppu).framebuffer as *mut u8 as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[u8; 23040]>() as usize,
    );
    let mut i: usize = 0;
    while i < (160 * 144) as usize {
        i = i.wrapping_add(1);
    }
    (*ppu).lcdc = 0x91;
    (*ppu).stat = 0x81;
    (*ppu).scy = 0;
    (*ppu).scx = 0;
    (*ppu).ly = 145;
    (*ppu).scanline = 145;
    (*ppu).lyc = 0;
    (*ppu).dma = (if !ctx.is_null() && (*ctx).config.model == GB_MODEL_CGB {
        0
    } else {
        0xff
    }) as u8;
    (*ppu).bgp = 0xfc;
    (*ppu).obp0 = 0xff;
    (*ppu).obp1 = 0xff;
    (*ppu).wy = 0;
    (*ppu).wx = 0;
    (*ppu).bgpi = 0xc0;
    (*ppu).obpi = 0xc0;
    (*ppu).opri = (if cgb_mode as i32 != 0 { 0 } else { 1 }) as u8;
    latch_scanline_registers(ppu);
    (*ppu).stat_irq_state = false;
    (*ppu).mode = PPU_MODE_VBLANK;
    (*ppu).visible_mode = PPU_MODE_VBLANK as u8;
    (*ppu).stat_irq_mode = PPU_MODE_VBLANK as u8;
    (*ppu).vblank_oam_irq_source = false;
    (*ppu).lcd_startup_phase = LCD_STARTUP_NONE as u8;
    (*ppu).mode_cycles = 4;
    (*ppu).mode3_length = 172;
    (*ppu).hblank_length = 204;
    (*ppu).draw_x = 0;
    (*ppu).draw_startup = 0;
    (*ppu).draw_stall = 0;
    (*ppu).visible_sprite_count = 0;
    (*ppu).line_sprite_height = 8;
    (*ppu).fetched_sprite_mask = 0;
    (*ppu).considered_bg_tiles = 0;
    (*ppu).window_line = 0;
    (*ppu).window_triggered = false;
    (*ppu).window_y_triggered = false;
    (*ppu).window_active_line = false;
    (*ppu).window_rendered_line = false;
    (*ppu).window_pixel_x = 0;
    (*ppu).frame_ready = false;
    if cgb_mode {
        ppu_fill_palette_ram(&raw mut (*ppu).bg_palette_ram as *mut u8, 0x7fff);
        ppu_fill_palette_ram(&raw mut (*ppu).obj_palette_ram as *mut u8, 0x7fff);
    } else if cgb_compat_mode {
        ppu_load_compatibility_palettes(ppu, ctx);
    } else {
        memset(
            &raw mut (*ppu).bg_palette_ram as *mut u8 as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[u8; 64]>() as usize,
        );
        memset(
            &raw mut (*ppu).obj_palette_ram as *mut u8 as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[u8; 64]>() as usize,
        );
    }
    if !ctx.is_null() {
        let mutable_ctx: *mut GBContext = ctx as *mut GBContext;
        *(*mutable_ctx).io.add(0x40) = (*ppu).lcdc;
        *(*mutable_ctx).io.add(0x41) = (*ppu).stat;
        *(*mutable_ctx).io.add(0x42) = (*ppu).scy;
        *(*mutable_ctx).io.add(0x43) = (*ppu).scx;
        *(*mutable_ctx).io.add(0x44) = (*ppu).ly;
        *(*mutable_ctx).io.add(0x45) = (*ppu).lyc;
        *(*mutable_ctx).io.add(0x46) = (*ppu).dma;
        *(*mutable_ctx).io.add(0x47) = (*ppu).bgp;
        *(*mutable_ctx).io.add(0x48) = (*ppu).obp0;
        *(*mutable_ctx).io.add(0x49) = (*ppu).obp1;
        *(*mutable_ctx).io.add(0x4a) = (*ppu).wy;
        *(*mutable_ctx).io.add(0x4b) = (*ppu).wx;
        *(*mutable_ctx).io.add(0x68) = ((*ppu).bgpi as i32 | 0x40) as u8;
        *(*mutable_ctx).io.add(0x6a) = ((*ppu).obpi as i32 | 0x40) as u8;
        *(*mutable_ctx).io.add(0x6c) = (0xfe | (*ppu).opri as i32 & 0x1) as u8;
    }
}
// The reference scanline path uses latched registers. The live dot renderer
// below samples changing registers as pixels leave the transfer pipeline.
const WIDTH: usize = 160;
const OAM_LIMIT: usize = 10;

fn window_visible(p: &GBPPU, color: bool) -> bool {
    p.latched_lcdc & 0x20 != 0
        && p.latched_wx <= 166
        && p.latched_wy <= p.ly
        && (color || p.latched_lcdc & 1 != 0)
}

fn tile_pixel(lo: u8, hi: u8, bit: u8) -> u8 {
    ((lo >> bit) & 1) | (((hi >> bit) & 1) << 1)
}

fn render_bg_scanline(
    p: &mut GBPPU,
    vram: &[u8],
    color: bool,
    raw: &mut [u8; WIDTH],
    priority: &mut [bool; WIDTH],
) {
    let lcdc = p.latched_lcdc;
    let window = window_visible(p, color);
    let start = usize::from(p.ly) * WIDTH;
    #[cfg(raster)]
    let pixels = p.framebuffer.get_mut();
    #[cfg(not(raster))]
    let pixels = &mut p.framebuffer;
    let Some(row) = pixels.get_mut(start..start + WIDTH) else {
        return;
    };
    if lcdc & 0x80 == 0 || (!color && lcdc & 1 == 0) {
        row.fill(0);
        return;
    }
    // WX is seven dots ahead of the first window pixel. With WX below 7
    // the left part of the tile has already scrolled off the display.
    let origin = i32::from(p.latched_wx) - 7;
    let mut x = 0;
    while x < WIDTH {
        let in_window = window && x as i32 >= origin;
        let (map, sx, sy) = if in_window {
            (
                get_window_tilemap_addr(lcdc),
                (x as i32 - origin) as u8,
                p.window_line,
            )
        } else {
            (
                get_bg_tilemap_addr(lcdc),
                (x as u8).wrapping_add(p.latched_scx),
                p.ly.wrapping_add(p.latched_scy),
            )
        };
        let tile = usize::from(map - 0x8000) + usize::from(sy / 8) * 32 + usize::from(sx / 8);
        let attr = if color {
            vram.get(tile + 0x2000).copied().unwrap_or(0xff)
        } else {
            0
        };
        let bank = usize::from(attr & 8 != 0) * 0x2000;
        let index = vram.get(tile).copied().unwrap_or(0xff);
        let line = if attr & 0x40 != 0 { 7 - sy % 8 } else { sy % 8 };
        let base = bank
            + usize::from(get_tile_data_addr(lcdc, index, false) - 0x8000)
            + usize::from(line) * 2;
        let lo = vram.get(base).copied().unwrap_or(0xff);
        let hi = vram.get(base + 1).copied().unwrap_or(0xff);
        let mut end = (x + 8 - usize::from(sx % 8)).min(WIDTH);
        if window && !in_window {
            end = end.min(origin as usize);
        }
        for screen in x..end {
            let col = sx % 8 + (screen - x) as u8;
            let pixel = tile_pixel(lo, hi, if attr & 0x20 != 0 { col } else { 7 - col });
            raw[screen] = pixel;
            priority[screen] = attr & 0x80 != 0;
            row[screen] = if color {
                pixel
            } else {
                apply_palette(pixel, p.latched_bgp)
            };
        }
        x = end;
    }
    if window {
        p.window_triggered = true;
        p.window_line = p.window_line.wrapping_add(1);
    }
}

fn render_sprites_scanline(
    p: &mut GBPPU,
    vram: &[u8],
    oam: &[u8],
    color: bool,
    raw: &[u8; WIDTH],
    priority: &[bool; WIDTH],
) {
    if p.latched_lcdc & 2 == 0 {
        return;
    }
    let height = if p.latched_lcdc & 4 != 0 { 16 } else { 8 };
    let mut sprites = [ScanlineSprite::default(); OAM_LIMIT];
    let mut count = 0;
    // Select in OAM order before applying horizontal priority. Offscreen
    // sprites still use one of the ten slots.
    for (index, entry) in oam.chunks_exact(4).enumerate() {
        let [y, x, tile, flags] = [entry[0], entry[1], entry[2], entry[3]];
        let mut line = i32::from(p.ly) + 16 - i32::from(y);
        if !(0..height).contains(&line) {
            continue;
        }
        if flags & 0x40 != 0 {
            line = height - 1 - line;
        }
        let tile = if height == 16 { tile & 0xfe } else { tile };
        let bank = usize::from(color && flags & 8 != 0) * 0x2000;
        let base = bank + usize::from(tile) * 16 + line as usize * 2;
        sprites[count] = ScanlineSprite {
            oam_index: index as i32,
            screen_x: i32::from(x) - 8,
            x_pos: x,
            flags,
            palette: if color { flags & 7 } else { (flags >> 4) & 1 },
            behind_bg: flags & 0x80 != 0,
            lo: vram.get(base).copied().unwrap_or(0xff),
            hi: vram.get(base + 1).copied().unwrap_or(0xff),
        };
        count += 1;
        if count == OAM_LIMIT {
            break;
        }
    }
    // At most ten objects. Stable insertion keeps equal X in OAM order.
    if !color || p.opri != 0 {
        for end in 1..count {
            let mut i = end;
            while i > 0 && sprites[i - 1].x_pos > sprites[i].x_pos {
                sprites.swap(i - 1, i);
                i -= 1;
            }
        }
    }
    let mut claimed = [false; WIDTH];
    for sprite in sprites.iter().take(count) {
        for col in 0..8 {
            let x = (sprite.screen_x + col) as usize;
            if x >= WIDTH || claimed[x] {
                continue;
            }
            let bit = if sprite.flags & 0x20 != 0 {
                col
            } else {
                7 - col
            };
            let pixel = tile_pixel(sprite.lo, sprite.hi, bit as u8);
            if pixel == 0 {
                continue;
            }
            // A hidden opaque sprite still masks lower priority sprites.
            claimed[x] = true;
            if raw[x] != 0
                && (!color || p.latched_lcdc & 1 != 0)
                && (priority[x] || sprite.behind_bg)
            {
                continue;
            }
            let palette = if sprite.palette == 0 {
                p.latched_obp0
            } else {
                p.latched_obp1
            };
            #[cfg(raster)]
            let pixels = p.framebuffer.get_mut();
            #[cfg(not(raster))]
            let pixels = &mut p.framebuffer;
            pixels[usize::from(p.ly) * WIDTH + x] = if color {
                pixel
            } else {
                apply_palette(pixel, palette)
            };
        }
    }
}
unsafe extern "C" fn ppu_fetch_background_dot(
    ppu: *const GBPPU,
    ctx: *const GBContext,
) -> DotBackgroundPixel {
    let mut pixel: DotBackgroundPixel = DotBackgroundPixel {
        raw_color: 0,
        palette: 0,
        priority: false,
    };
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    let bg_enabled: bool = cgb_mode as i32 != 0 || (*ppu).lcdc as i32 & 0x1 != 0;
    let in_window: bool = (*ppu).window_active_line;
    let mut tilemap_addr: u16 = 0;
    let mut source_x: i32 = 0;
    let mut source_y: i32 = 0;
    if !bg_enabled {
        return pixel;
    }
    if in_window {
        source_x = (*ppu).window_pixel_x as i32;
        source_y = (*ppu).window_line as i32;
        tilemap_addr = get_window_tilemap_addr((*ppu).lcdc);
    } else {
        source_x = (*ppu).draw_x as i32 + draw_scroll(&*ppu) as i32 & 0xff;
        source_y = (*ppu).ly as i32 + (*ppu).scy as i32 & 0xff;
        tilemap_addr = get_bg_tilemap_addr((*ppu).lcdc);
    }
    let mut pixel_x: u8 = (source_x & 7) as u8;
    let mut pixel_y: u8 = (source_y & 7) as u8;
    let tile_x: u8 = (source_x >> 3 & 31) as u8;
    let tile_y: u8 = (source_y >> 3 & 31) as u8;
    let map_entry: u16 = (tilemap_addr as u32)
        .wrapping_add((tile_y as u32).wrapping_mul(32))
        .wrapping_add(tile_x as u32) as u16;
    let tile_idx: u8 = vram_read_bank(ctx, 0, map_entry) as u8;
    let mut tile_bank: u8 = 0;
    let mut attr: u8 = 0;
    if cgb_mode {
        attr = vram_read_bank(ctx, 1, map_entry);
        pixel.palette = (attr as i32 & 0x7) as u8;
        tile_bank = (if attr as i32 & 0x8 != 0 { 1 } else { 0 }) as u8;
        pixel.priority = attr as i32 & 0x80 != 0;
        if attr as i32 & 0x20 != 0 {
            pixel_x = (7 - pixel_x as i32) as u8;
        }
        if attr as i32 & 0x40 != 0 {
            pixel_y = (7 - pixel_y as i32) as u8;
        }
    }
    let tile_addr: u16 = get_tile_data_addr((*ppu).lcdc, tile_idx, false) as u16;
    let lo: u8 = vram_read_bank(
        ctx,
        tile_bank,
        (tile_addr as u32).wrapping_add((pixel_y as u32).wrapping_mul(2)) as u16,
    ) as u8;
    let hi: u8 = vram_read_bank(
        ctx,
        tile_bank,
        (tile_addr as u32)
            .wrapping_add((pixel_y as u32).wrapping_mul(2))
            .wrapping_add(1) as u16,
    ) as u8;
    let bit: i32 = 7 - pixel_x as i32;
    pixel.raw_color = ((lo as i32 >> bit) as u32 & 1 | ((hi as i32 >> bit) as u32 & 1) << 1) as u8;
    return pixel;
}
unsafe extern "C" fn ppu_fetch_object_dot(
    ppu: *const GBPPU,
    ctx: *const GBContext,
) -> DotObjectPixel {
    let mut chosen: DotObjectPixel = DotObjectPixel {
        present: false,
        raw_color: 0,
        palette: 0,
        behind_bg: false,
    };
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    let dmg_priority: bool = !cgb_mode || (*ppu).opri as i32 != 0;
    let mut chosen_x: i32 = 256;
    let mut chosen_index: i32 = 256;
    if (*ppu).lcdc as i32 & 0x2 == 0 {
        return chosen;
    }
    let mut slot: u8 = 0;
    while (slot as i32) < (*ppu).visible_sprite_count as i32 {
        let oam_entry_slot: i32 = i32::from((*ppu).visible_sprite_indices[slot as usize]);
        let screen_x: i32 = (*ppu).visible_sprite_x[slot as usize] as i32 - 8;
        let sprite_pixel: i32 = (*ppu).draw_x as i32 - screen_x;
        if !(sprite_pixel < 0 || sprite_pixel >= 8) {
            let oam_offset: usize = (oam_entry_slot as usize).wrapping_mul(4);
            let tile_byte: u8 = *(*ctx).oam.offset(oam_offset.wrapping_add(2) as isize);
            let flags: u8 = *(*ctx).oam.offset(oam_offset.wrapping_add(3) as isize);
            let mut line: i32 =
                (*ppu).ly as i32 - ((*ppu).visible_sprite_y[slot as usize] as i32 - 16);
            let mut tile: u8 = tile_byte;
            let mut bank: u8 = 0;
            if (*ppu).line_sprite_height as i32 == 16 {
                tile = (tile as i32 & 0xfe) as u8;
            }
            if flags as i32 & 0x40 != 0 {
                line = (*ppu).line_sprite_height as i32 - 1 - line;
            }
            if !(line < 0 || line >= (*ppu).line_sprite_height as i32) {
                if cgb_mode as i32 != 0 && flags as i32 & 0x8 != 0 {
                    bank = 1;
                }
                let tile_addr: u16 = 0x8000u32
                    .wrapping_add((tile as u32).wrapping_mul(16))
                    .wrapping_add((line as u32).wrapping_mul(2))
                    as u16;
                let lo: u8 = vram_read_bank(ctx, bank, tile_addr) as u8;
                let hi: u8 =
                    vram_read_bank(ctx, bank, (tile_addr as u32).wrapping_add(1) as u16) as u8;
                let bit: i32 = if flags as i32 & 0x20 != 0 {
                    sprite_pixel
                } else {
                    7 - sprite_pixel
                };
                let raw: u8 =
                    ((lo as i32 >> bit) as u32 & 1 | ((hi as i32 >> bit) as u32 & 1) << 1) as u8;
                if !(raw as i32 == 0) {
                    let mut wins: bool = !chosen.present;
                    if !wins && dmg_priority as i32 != 0 {
                        wins = screen_x < chosen_x
                            || screen_x == chosen_x && oam_entry_slot < chosen_index;
                    } else if !wins {
                        wins = oam_entry_slot < chosen_index;
                    }
                    if wins {
                        chosen.present = true;
                        chosen.raw_color = raw;
                        chosen.palette = (if cgb_mode as i32 != 0 {
                            flags as i32 & 0x7
                        } else if flags as i32 & 0x10 != 0 {
                            1
                        } else {
                            0
                        }) as u8;
                        chosen.behind_bg = flags as i32 & 0x80 != 0;
                        chosen_x = screen_x;
                        chosen_index = oam_entry_slot;
                    }
                }
            }
        }
        slot = slot.wrapping_add(1);
    }
    return chosen;
}
unsafe extern "C" fn ppu_render_dot(ppu: *mut GBPPU, ctx: *mut GBContext) {
    let framebuffer_index: usize = ((*ppu).ly as usize)
        .wrapping_mul(160)
        .wrapping_add((*ppu).draw_x as usize);
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    let bg: DotBackgroundPixel = ppu_fetch_background_dot(ppu, ctx);
    let obj: DotObjectPixel = ppu_fetch_object_dot(ppu, ctx);
    let mut use_object: bool = obj.present;
    if use_object as i32 != 0 && bg.raw_color as i32 != 0 {
        if cgb_mode {
            if (*ppu).lcdc as i32 & 0x1 != 0
                && (bg.priority as i32 != 0 || obj.behind_bg as i32 != 0)
            {
                use_object = false;
            }
        } else if obj.behind_bg {
            use_object = false;
        }
    }
    if use_object {
        let palette_reg: u8 = (if obj.palette as i32 != 0 {
            (*ppu).obp1 as i32
        } else {
            (*ppu).obp0 as i32
        }) as u8;
        *(&raw mut (*ppu).framebuffer).cast::<u8>().add(framebuffer_index as usize) = (if cgb_mode as i32 != 0 {
            obj.raw_color as i32
        } else {
            apply_palette(obj.raw_color, palette_reg) as i32
        }) as u8;
    } else {
        *(&raw mut (*ppu).framebuffer).cast::<u8>().add(framebuffer_index as usize) = (if cgb_mode as i32 != 0 {
            bg.raw_color as i32
        } else {
            apply_palette(bg.raw_color, (*ppu).bgp) as i32
        }) as u8;
    };
}
static mut line_objects: LineObjects = LineObjects {
    count: [0; 144],
    slot: [[0; 10]; 144],
    oam: [0; 160],
    height: 0,
    active: false,
};
// Only the tracked renderer owns all writes. For external contexts the
// caller may edit the backing buffer directly, so always compare its bytes.
static mut indexed_owner: *const GBContext = core::ptr::null();

#[inline(always)]
pub(super) unsafe fn invalidate_objects() {
    indexed_owner = core::ptr::null();
    line_objects.active = false;
}

#[inline(always)]
unsafe fn objects_match(c: *const GBContext) -> bool {
    if indexed_owner == c {
        return true;
    }
    if memcmp((*c).oam.cast(), (&raw const line_objects.oam).cast(), 160) != 0 {
        return false;
    }
    if c == tracked_video {
        indexed_owner = c;
    }
    true
}

unsafe extern "C" fn index_objects(p: *const GBPPU, c: *const GBContext) {
    let height: u32 = (if (*p).lcdc as i32 & 0x4 != 0 { 16 } else { 8 }) as u32;
    if height == line_objects.height as u32
        && objects_match(c)
    {
        return;
    }
    indexed_owner = if c == tracked_video { c } else { core::ptr::null() };
    line_objects.height = height as u8;
    memcpy(
        &raw mut line_objects.oam as *mut u8 as *mut ::core::ffi::c_void,
        (*c).oam as *const ::core::ffi::c_void,
        160,
    );
    memset(
        &raw mut line_objects.count as *mut u8 as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[u8; 144]>() as usize,
    );
    let mut i: u32 = 0;
    while i < 40 {
        let top: i32 = *(*c).oam.offset(i.wrapping_mul(4) as isize) as i32 - 16;
        let mut end: i32 = top + height as i32;
        if end > 144 {
            end = 144;
        }
        let mut y: i32 = if top < 0 { 0 } else { top };
        while y < end {
            let count: u32 = line_objects.count[y as usize] as u32;
            if count < 10 {
                line_objects.slot[y as usize][count as usize] = i as u8;
                line_objects.count[y as usize] = count.wrapping_add(1) as u8;
            }
            y += 1;
        }
        i = i.wrapping_add(1);
    }
}
unsafe extern "C" fn ppu_select_line_sprites(ppu: *mut GBPPU, ctx: *const GBContext) {
    (*ppu).visible_sprite_count = 0;
    (*ppu).line_sprite_height = (if (*ppu).lcdc as i32 & 0x4 != 0 { 16 } else { 8 }) as u8;
    if !line_objects.active
        && (*ctx).config.model == GB_MODEL_DMG
        && line_objects.height as i32 == (*ppu).line_sprite_height as i32
        && objects_match(ctx)
    {
        line_objects.active = true;
    }
    if line_objects.active as i32 != 0 && ((*ppu).ly as i32) < 144 {
        let y: u32 = (*ppu).ly as u32;
        (*ppu).visible_sprite_count = line_objects.count[y as usize];
        let mut i: u32 = 0;
        while i < (*ppu).visible_sprite_count as u32 {
            let line_sprite_idx: u32 = u32::from(line_objects.slot[y as usize][i as usize]);
            (*ppu).visible_sprite_indices[i as usize] = line_sprite_idx as u8;
            (*ppu).visible_sprite_x[i as usize] = *(*ctx)
                .oam
                .offset(line_sprite_idx.wrapping_mul(4).wrapping_add(1) as isize);
            (*ppu).visible_sprite_y[i as usize] =
                *(*ctx).oam.offset(line_sprite_idx.wrapping_mul(4) as isize);
            i = i.wrapping_add(1);
        }
        return;
    }
    let mut index_0: u8 = 0;
    while (index_0 as i32) < 40 && ((*ppu).visible_sprite_count as i32) < 10 {
        let offset: usize = (index_0 as usize).wrapping_mul(4);
        let y_0: u8 = *(*ctx).oam.offset(offset as isize);
        let screen_y: i32 = y_0 as i32 - 16;
        if !(((*ppu).ly as i32) < screen_y
            || (*ppu).ly as i32 >= screen_y + (*ppu).line_sprite_height as i32)
        {
            let fresh2 = (*ppu).visible_sprite_count;
            (*ppu).visible_sprite_count = (*ppu).visible_sprite_count.wrapping_add(1);
            let slot: u8 = fresh2;
            (*ppu).visible_sprite_indices[slot as usize] = index_0;
            (*ppu).visible_sprite_x[slot as usize] =
                *(*ctx).oam.offset(offset.wrapping_add(1) as isize);
            (*ppu).visible_sprite_y[slot as usize] = y_0;
        }
        index_0 = index_0.wrapping_add(1);
    }
}
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn ppu_begin_dot_transfer(ppu: *mut GBPPU, ctx: *const GBContext) {
    latch_scanline_registers(ppu);
    ppu_select_line_sprites(ppu, ctx);
    (*ppu).mode_cycles = 0;
    (*ppu).mode3_length = 0;
    (*ppu).draw_x = 0;
    (*ppu).draw_startup = 12u32.wrapping_add((*ppu).scx as u32 & 7) as u8;
    (*ppu).draw_stall = 0;
    (*ppu).fetched_sprite_mask = 0;
    (*ppu).considered_bg_tiles = 0;
    (*ppu).window_active_line = false;
    (*ppu).window_rendered_line = false;
    (*ppu).window_pixel_x = 0;
    if (*ppu).ly as i32 == (*ppu).wy as i32 {
        (*ppu).window_y_triggered = true;
    }
}
unsafe extern "C" fn ppu_try_start_window(ppu: *mut GBPPU, ctx: *const GBContext) -> bool {
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    let bg_visible: bool = cgb_mode as i32 != 0 || (*ppu).lcdc as i32 & 0x1 != 0;
    if (*ppu).window_active_line as i32 != 0
        || !(*ppu).window_y_triggered
        || (*ppu).lcdc as i32 & 0x20 == 0
        || !bg_visible
        || (*ppu).wx as i32 > 166
    {
        return false;
    }
    let mut trigger_x: i32 = (*ppu).wx as i32 - 7;
    if trigger_x < 0 {
        trigger_x = 0;
    }
    if (*ppu).draw_x as i32 != trigger_x {
        return false;
    }
    (*ppu).window_active_line = true;
    (*ppu).window_rendered_line = true;
    (*ppu).window_triggered = true;
    (*ppu).window_pixel_x = (if ((*ppu).wx as i32) < 7 {
        (7 - (*ppu).wx as i32) as u8 as i32
    } else {
        0
    }) as u8;
    (*ppu).draw_stall = (if (*ppu).wx as i32 == 0 && (*ppu).scx as i32 & 7 != 0 {
        4
    } else {
        5
    }) as u8;
    return true;
}
unsafe extern "C" fn ppu_begin_object_fetches(ppu: *mut GBPPU, ctx: *const GBContext) -> u32 {
    let mut penalty: u32 = 0;
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    let mut slot: u8 = 0;
    while (slot as i32) < (*ppu).visible_sprite_count as i32 {
        let bit: u16 = ((1) << slot as i32) as u16;
        if !((*ppu).fetched_sprite_mask as i32 & bit as i32 != 0) {
            let sprite_pos: u8 = (*ppu).visible_sprite_x[slot as usize];
            let screen_x: i32 = sprite_pos as i32 - 8;
            let trigger_x: i32 = if screen_x < 0 { 0 } else { screen_x };
            if !(trigger_x >= 160 || trigger_x != (*ppu).draw_x as i32) {
                (*ppu).fetched_sprite_mask =
                    ((*ppu).fetched_sprite_mask as i32 | bit as i32) as u16;
                if !(!cgb_mode && (*ppu).lcdc as i32 & 0x2 == 0) {
                    let source_x: i32 = if (*ppu).window_active_line as i32 != 0 {
                        (*ppu).window_pixel_x as i32
                    } else {
                        screen_x + (*ppu).scx as i32 & 0xff
                    };
                    let tile: u32 = (source_x >> 3 & 31) as u32
                        | (if (*ppu).window_active_line as i32 != 0 {
                            32
                        } else {
                            0
                        });
                    let tile_bit: u64 = (1) << tile;
                    if (*ppu).considered_bg_tiles & tile_bit == 0 {
                        let pixels_right: i32 = 7 - (source_x & 7);
                        if pixels_right > 2 {
                            penalty = penalty.wrapping_add((pixels_right - 2) as u32);
                        }
                        (*ppu).considered_bg_tiles |= tile_bit;
                    }
                    penalty = penalty.wrapping_add(6);
                }
            }
        }
        slot = slot.wrapping_add(1);
    }
    return penalty;
}
unsafe extern "C" fn ppu_draw_one_dot(ppu: *mut GBPPU, ctx: *mut GBContext) -> bool {
    if (*ppu).draw_startup as i32 > 0 {
        (*ppu).draw_startup = (*ppu).draw_startup.wrapping_sub(1);
        return false;
    }
    if (*ppu).draw_stall as i32 > 0 {
        (*ppu).draw_stall = (*ppu).draw_stall.wrapping_sub(1);
        return false;
    }
    if ppu_try_start_window(ppu, ctx) {
        return false;
    }
    let object_penalty: u32 = ppu_begin_object_fetches(ppu, ctx) as u32;
    if object_penalty > 0 {
        (*ppu).draw_stall = object_penalty.wrapping_sub(1) as u8;
        return false;
    }
    ppu_render_dot(ppu, ctx);
    (*ppu).draw_x = (*ppu).draw_x.wrapping_add(1);
    if (*ppu).window_active_line {
        (*ppu).window_pixel_x = (*ppu).window_pixel_x.wrapping_add(1);
    }
    return (*ppu).draw_x as i32 >= 160;
}
#[no_mangle]
pub unsafe extern "C" fn ppu_render_scanline(ppu: *mut GBPPU, ctx: *mut GBContext) {
    s3_invalidate_lines();
    let color = ppu_is_cgb_mode(ctx);
    if !gbrt_rgb_framebuffer_enabled && (*ctx).ppu_trace_file.is_null() {
        if window_visible(&*ppu, color) {
            (*ppu).window_triggered = true;
            (*ppu).window_line = (*ppu).window_line.wrapping_add(1);
        }
        return;
    }
    if !(*ctx).ppu_trace_file.is_null() && (*ppu).ly as i32 == 0 {
        gbrt_log_oam_snapshot(
            ctx,
            b"scanline-0\0" as *const u8 as *const ::core::ffi::c_char,
        );
    }
    if !(*ctx).ppu_trace_file.is_null() {
        gbrt_log_ppu_scanline(
            ctx,
            (*ppu).ly,
            (*ppu).mode as u8,
            (*ppu).lcdc,
            (*ppu).stat,
            (*ppu).scx,
            (*ppu).scy,
            (*ppu).wx,
            (*ppu).wy,
            (*ppu).bgp,
            (*ppu).obp0,
            (*ppu).obp1,
            (*ppu).window_line,
            (*ppu).window_triggered,
        );
    }
    // The mapped banks are separate allocations from the PPU. Borrow
    // only after the trace callbacks, which can re-enter the runtime.
    let vram = if (*ctx).vram.is_null() {
        &[][..]
    } else {
        core::slice::from_raw_parts((*ctx).vram, if color { 16384 } else { 8192 })
    };
    let oam = if (*ctx).oam.is_null() {
        &[][..]
    } else {
        core::slice::from_raw_parts((*ctx).oam, 160)
    };
    let mut raw = [0; WIDTH];
    let mut priority = [false; WIDTH];
    render_bg_scanline(&mut *ppu, vram, color, &mut raw, &mut priority);
    render_sprites_scanline(&mut *ppu, vram, oam, color, &raw, &priority);
}
unsafe extern "C" fn convert_to_rgb(ppu: *mut GBPPU) {
    static mut convert_count: i32 = 0;
    if !gbrt_rgb_framebuffer_enabled {
        return;
    }
    let mut i: i32 = 0;
    while i < 160 * 144 {
        i += 1;
    }
    convert_count += 1;
    if convert_count <= 5 || convert_count % 60 == 0 {
        let has_content: bool =
            dbg_has_nonzero_pixels(&raw mut (*ppu).framebuffer as *mut u8, 160 * 144);
        dbg_dump_framebuffer(&raw mut (*ppu).framebuffer as *mut u8, 160);
    }
}
unsafe extern "C" fn update_stat(ppu: *mut GBPPU, ctx: *mut GBContext) {
    (*ppu).stat = ((*ppu).stat as i32 & !(0x3) | (*ppu).visible_mode as i32 & 0x3) as u8;
    if (*ppu).ly as i32 == (*ppu).lyc as i32 {
        (*ppu).stat = ((*ppu).stat as i32 | 0x4) as u8;
    } else {
        (*ppu).stat = ((*ppu).stat as i32 & !(0x4) as u8 as i32) as u8;
    }
    *(*ctx).io.add(0x41) = (*ppu).stat;
    *(*ctx).io.add(0x44) = (*ppu).ly;
}
unsafe extern "C" fn update_stat_deferring_lyc_rise(ppu: *mut GBPPU, ctx: *mut GBContext) {
    let previous_match: u8 = ((*ppu).stat as i32 & 0x4) as u8;
    update_stat(ppu, ctx);
    if previous_match == 0 && (*ppu).stat as i32 & 0x4 != 0 {
        (*ppu).stat = ((*ppu).stat as i32 & !(0x4) as u8 as i32) as u8;
        *(*ctx).io.add(0x41) = (*ppu).stat;
    }
}
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe extern "C" fn check_stat_interrupt(
    ppu: *mut GBPPU,
    ctx: *mut GBContext,
    reason: *const ::core::ffi::c_char,
) {
    if (*ppu).stat as i32 & 0x78 == 0 && (*ctx).ppu_trace_file.is_null() {
        (*ppu).stat_irq_state = false;
        return;
    }
    let mut source_state_mask: u8 = 0;
    let mut source_enable_mask: u8 = 0;
    let mut active_source_mask: u8 = 0;
    let previous_state: bool = (*ppu).stat_irq_state;
    let mut current_state: bool = false;
    if (*ppu).stat_irq_mode as i32 == PPU_MODE_HBLANK as i32 {
        source_state_mask = (source_state_mask as i32 | 0x1) as u8;
    }
    if (*ppu).stat_irq_mode as i32 == PPU_MODE_VBLANK as i32 {
        source_state_mask = (source_state_mask as i32 | 0x2) as u8;
    }
    if (*ppu).stat_irq_mode as i32 == PPU_MODE_OAM as i32 {
        source_state_mask = (source_state_mask as i32 | 0x4) as u8;
    }
    if (*ppu).vblank_oam_irq_source {
        source_state_mask = (source_state_mask as i32 | 0x4) as u8;
    }
    if (*ppu).stat as i32 & 0x4 != 0 {
        source_state_mask = (source_state_mask as i32 | 0x8) as u8;
    }
    if (*ppu).stat as i32 & 0x8 != 0 {
        source_enable_mask = (source_enable_mask as i32 | 0x1) as u8;
    }
    if (*ppu).stat as i32 & 0x10 != 0 {
        source_enable_mask = (source_enable_mask as i32 | 0x2) as u8;
    }
    if (*ppu).stat as i32 & 0x20 != 0 {
        source_enable_mask = (source_enable_mask as i32 | 0x4) as u8;
    }
    if (*ppu).stat as i32 & 0x40 != 0 {
        source_enable_mask = (source_enable_mask as i32 | 0x8) as u8;
    }
    active_source_mask = (source_state_mask as i32 & source_enable_mask as i32) as u8;
    current_state = active_source_mask as i32 != 0;
    if !(*ctx).ppu_trace_file.is_null() {
        gbrt_log_stat_irq_check(
            ctx,
            reason,
            (*ppu).ly,
            (*ppu).mode as u8,
            (*ppu).stat,
            source_state_mask,
            source_enable_mask,
            active_source_mask,
            previous_state,
            current_state,
        );
    }
    if current_state as i32 != 0 && !previous_state {
        let if_before: u8 = *(*ctx).io.add(0xf);
        let ref mut fresh1 = *(*ctx).io.add(0xf);
        *fresh1 = (*fresh1 as i32 | 0x2) as u8;
        if !(*ctx).ppu_trace_file.is_null() {
            gbrt_log_stat_irq_request(
                ctx,
                reason,
                (*ppu).ly,
                (*ppu).mode as u8,
                (*ppu).stat,
                active_source_mask,
                if_before,
                *(*ctx).io.add(0xf),
            );
        }
    }
    (*ppu).stat_irq_state = current_state;
}
static mut dmg_rows: [DmgTileRow; 128] = [DmgTileRow {
    key: 0,
    shades: [0; 8],
}; 128];
#[inline]
unsafe extern "C" fn dmg_decode(p: *const GBPPU, lo: u32, hi: u32) -> *mut DmgTileRow {
    let key: u32 = 0x1000000 | (((*p).bgp as i32) << 16) as u32 | hi << 8 | lo;
    let row: *mut DmgTileRow = (&raw mut dmg_rows as *mut DmgTileRow)
        .offset(((lo ^ hi.wrapping_mul(37) ^ lo >> 4 ^ hi >> 3) & 127) as isize)
        as *mut DmgTileRow;
    if (*row).key != key as u32 {
        static mut lut: [PaletteEntry; 256] = [PaletteEntry {
            palette: 0,
            shades: [0; 4],
        }; 256];
        let mut k: u32 = 0;
        while k < 8 {
            let idx: u32 = lo >> k & 15 | (hi >> k & 15) << 4;
            if lut[idx as usize].palette != 256u32.wrapping_add((*p).bgp as u32) {
                let mut b: u32 = 0;
                while b < 4 {
                    let raw: u32 = idx >> b & 1 | idx >> b.wrapping_add(3) & 2;
                    let shade: u8 = apply_palette(raw as u8, (*p).bgp);
                    lut[idx as usize].shades[3u32.wrapping_sub(b) as usize] = shade;
                    b = b.wrapping_add(1);
                }
                lut[idx as usize].palette = 256u32.wrapping_add((*p).bgp as u32);
            }
            // Both repr(C) records start with a u32 and the shade
            // arrays follow it at offset four. Copy four shades together.
            let src = (&raw const lut[idx as usize].shades).cast::<u32>();
            let dst = (&raw mut (*row).shades).cast::<u32>();
            dst.add(1 - (k >> 2) as usize).write(src.read());
            k = k.wrapping_add(4);
        }
        (*row).key = key as u32;
    }
    return row;
}
#[inline]
unsafe fn flat_pixels(dst: *mut u8, bgp: u8, len: u32) -> bool {
    let shade = bgp & 3;
    if bgp != shade * 85 { return false; }
    core::ptr::write_bytes(dst, shade, len as usize);
    true
}

#[derive(Clone, Copy)]
struct Surface {
    pixels: *mut u8,
    ly: u8,
    scy: u8,
    bgp: u8,
}
impl Surface {
    #[inline(always)]
    unsafe fn live(p: *mut GBPPU) -> Self {
        Self { pixels: (&raw mut (*p).framebuffer).cast(), ly: (*p).ly, scy: (*p).scy, bgp: (*p).bgp }
    }
}

#[cfg(raster)]
#[path = "raster.rs"]
pub(crate) mod raster;

#[inline]
unsafe extern "C" fn quartets(pal: u32) -> *const Quartet {
    static mut table: [Quartet; 256] = [Quartet { shades: 0 }; 256];
    static mut tag: u32 = 0;
    if tag != pal.wrapping_add(1) {
        tag = pal.wrapping_add(1);
        let mut i: u32 = 0;
        while i < 256 {
            let a: u32 = pal >> (i >> 2 & 2 | i >> 5 & 4) & 3;
            let b: u32 = pal >> (i >> 1 & 2 | i >> 4 & 4) & 3;
            let c: u32 = pal >> (i & 2 | i >> 3 & 4) & 3;
            let d: u32 = pal >> (i << 1 & 2 | i >> 2 & 4) & 3;
            table[i as usize] = Quartet {
                shades: a as u32 | (b as u32) << 8 | (c as u32) << 16 | (d as u32) << 24,
            };
            i = i.wrapping_add(1);
        }
    }
    return &raw mut table as *mut Quartet;
}
#[no_mangle]
pub static mut use_local: bool = false;
#[no_mangle]
pub static mut strip_mem: [*mut ::core::ffi::c_void; 12] =
    [::core::ptr::null::<::core::ffi::c_void>() as *mut ::core::ffi::c_void; 12];
// The strip holds 184 pixels, aligned to a word. The viewport begins
// at 0..=23 and spans 160 bytes. Joining adjacent words avoids unaligned
// loads on fine scroll, with at most one extra word read inside the strip.
#[inline(always)]
unsafe fn copy_scrolled<const SHIFT: u32>(out: *mut u32, src: *const u32) {
    let mut carry = src.read();
    // Eight words share address arithmetic and the loop branch on Xtensa.
    for block in 0..5 {
        let base = block * 8;
        macro_rules! emit {
            ($i:literal) => {{
                let next = src.add(base + $i + 1).read();
                out.add(base + $i).write((carry >> SHIFT) | (next << (32 - SHIFT)));
                carry = next;
            }};
        }
        emit!(0);
        emit!(1);
        emit!(2);
        emit!(3);
        emit!(4);
        emit!(5);
        emit!(6);
        emit!(7);
    }
}

#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn copy_view(out: *mut u8, strip: *const u8, offset: usize) {
    debug_assert!(offset <= 23);
    if cfg!(target_endian = "little") && out.cast::<u32>().is_aligned() {
        let dst = out.cast::<u32>();
        let src = strip.cast::<u32>().add(offset / 4);
        match offset & 3 {
            1 => copy_scrolled::<8>(dst, src),
            2 => copy_scrolled::<16>(dst, src),
            3 => copy_scrolled::<24>(dst, src),
            _ => core::ptr::copy_nonoverlapping(src, dst, 40),
        }
    } else {
        core::ptr::copy_nonoverlapping(strip.add(offset), out, 160);
    }
}

// Scrolling by one tile retains 20 tile words. The two slices are
// halfword aligned, but never both word aligned. Avoid a bytewise ROM
// comparison on Xtensa and stop on the first different tile.
#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn shifted_match(a: *const u16, b: *const u16) -> bool {
    (0..20).all(|i| *a.add(i) == *b.add(i))
}

// Load each group before storing it and walk away from the unread end.
// The incoming edge is filled by source_words. Leave word 21 untouched.
#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
fn slide_tiles(words: &mut [u16; 22], right: bool) {
    for step in 0..5 {
        let base = if right { 16 - 4 * step } else { 4 * step };
        let src = base + usize::from(!right);
        let dst = base + usize::from(right);
        let group = [words[src], words[src + 1], words[src + 2], words[src + 3]];
        for (offset, word) in group.into_iter().enumerate() {
            words[dst + offset] = word;
        }
    }
}

// Recenter the 160 retained pixels by three tiles. Strip has u32
// alignment and its shade array starts 48 bytes into the structure.
#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
fn slide_pixels(strip: &mut Strip, right: bool) {
    let p = strip.shades.as_mut_ptr().cast::<u32>();
    debug_assert!(p.is_aligned());
    for step in 0..10 {
        let base = if right { 36 - 4 * step } else { 4 * step };
        let src = base + if right { 0 } else { 6 };
        let dst = base + if right { 6 } else { 0 };
        // Four words at a time, with six words between source and
        // destination. Both groups are inside the 46-word array.
        unsafe { core::ptr::copy_nonoverlapping(p.add(src), p.add(dst), 4) }
    }
}

// Compare a full strip exactly. The final halfword must be checked
// separately, as the word after it belongs to the next field.
#[inline(always)]
unsafe fn same_strip(a: *const u16, b: *const u16, n: usize) -> bool {
    if n != 21 || !b.cast::<u32>().is_aligned() {
        return memcmp(a.cast(), b.cast(), 2 * n) == 0;
    }
    // Strip.words starts immediately after the aligned u32 tag.
    debug_assert!(a.cast::<u32>().is_aligned());
    if *a.add(20) != *b.add(20) {
        return false;
    }
    for i in 0..10 {
        if a.cast::<u32>().add(i).read() != b.cast::<u32>().add(i).read() {
            return false;
        }
    }
    true
}

#[inline]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn blit_tiles(
    surface: Surface,
    words: *const u16,
    dst: u32,
    mut skip: u32,
    mut len: u32,
    left: u32,
    right: u32,
) {
    if len == 0 {
        return;
    }
    if flat_pixels(surface.pixels.add(dst as usize), surface.bgp, len) {
        return;
    }
    let n: u32 = if len == 160 {
        21
    } else {
        skip.wrapping_add(len).wrapping_add(7).wrapping_div(8)
    };
    let idx: u32 = ((surface.ly as i32 + surface.scy as i32) % 144) as u32;
    let cache: *mut Strip = strip_mem[idx.wrapping_div(12) as usize] as *mut Strip;
    if cache.is_null() {
        abort();
    }
    let entry: *mut Strip = cache.offset(idx.wrapping_rem(12) as isize) as *mut Strip;
    let tag: u32 = n << 8 | surface.bgp as u32;
    let mut out: *mut u8 = surface.pixels.offset(dst as isize);
    let mut origin: u32 = (*entry).start;
    if (*entry).tag != tag
        || !same_strip((&raw const (*entry).words).cast(), words, n as usize)
    {
        let mut lo: u32 = 0;
        let mut hi: u32 = n;
        if n == 21
            && (*entry).tag == tag
            && shifted_match((&raw const (*entry).words).cast::<u16>().add(1), words)
        {
            if origin == 2 {
                slide_pixels(&mut *entry, false);
                origin = 0;
            } else {
                origin = origin.wrapping_add(1);
            }
            slide_tiles(&mut (*entry).words, false);
            lo = 20;
        } else if n == 21
            && (*entry).tag == tag
            && shifted_match((&raw const (*entry).words).cast::<u16>(), words.add(1))
        {
            if origin == 0 {
                slide_pixels(&mut *entry, true);
                origin = 2;
            } else {
                origin = origin.wrapping_sub(1);
            }
            slide_tiles(&mut (*entry).words, true);
            hi = 1;
        } else if (*entry).tag == tag {
            while lo < hi && *words.offset(lo as isize) as i32 == (*entry).words[lo as usize] as i32
            {
                lo = lo.wrapping_add(1);
            }
            while hi > lo
                && *words.offset(hi.wrapping_sub(1) as isize) as i32
                    == (*entry).words[hi.wrapping_sub(1) as usize] as i32
            {
                hi = hi.wrapping_sub(1);
            }
        } else {
            origin = 1;
        }
        (*entry).start = origin;
        (*entry).tag = tag;
        // Shifted rows retained twenty words. Other partial
        // matches have equal ends. Only store words we decode.
        let temp: *mut u8 =
            (&raw mut (*entry).shades as *mut u8).offset(origin.wrapping_mul(8) as isize);
        let table: *const Quartet = quartets(surface.bgp as u32);
        let mut i: u32 = lo;
        while i < hi {
            let bits: u32 = *words.offset(i as isize) as u32;
            (*entry).words[i as usize] = bits as u16;
            let a: *const Quartet = table.offset((bits >> 4 & 15 | bits >> 8 & 240) as isize);
            let b: *const Quartet = table.offset((bits & 15 | bits >> 4 & 240) as isize);
            let q: *mut Word =
                temp.offset(i.wrapping_mul(8) as isize) as *mut ::core::ffi::c_void as *mut Word;
            *q.add(0) = (*a).shades as Word;
            *q.add(1) = (*b).shades as Word;
            i = i.wrapping_add(1);
        }
    }
    if len == 160 && left == 0 && right == 160 {
        copy_view(out, (&raw const (*entry).shades).cast(), (origin * 8 + skip) as usize);
        return;
    }
    let temp_0: *const u8 =
        (&raw mut (*entry).shades as *mut u8).offset(origin.wrapping_mul(8) as isize);
    if len == 160 {
        skip = skip.wrapping_add(left);
        out = out.offset(left as isize);
        len = right.wrapping_sub(left);
    }
    memcpy(
        out as *mut ::core::ffi::c_void,
        temp_0.offset(skip as isize) as *const ::core::ffi::c_void,
        len as usize,
    );
}
#[rustfmt::skip]
unsafe fn render_transfer<const TIMING: bool, const PIXELS: bool>(
    surface: Surface,
    p: *mut GBPPU,
    ctx: *const GBContext,
    k: *const LineKey,
    left: u32,
    right: u32,
) {
    let mut cut: u32 = 160;
    let mut first: u32 = 0;
    let mut dots = if TIMING { 160 + (*p).draw_startup as u32 } else { 0 };
    if (*k).lcdc as i32 & (0x20 | 0x1) == 0x20 | 0x1
        && (*k).wy_trigger as i32 != 0
        && (*k).wx as i32 <= 166
    {
        cut = (if ((*k).wx as i32) < 7 {
            0
        } else {
            (*k).wx as i32 - 7
        }) as u32;
        first = (if ((*k).wx as i32) < 7 {
            7 - (*k).wx as i32
        } else {
            0
        }) as u32;
        dots = dots.wrapping_add(
            (if (*k).wx as i32 == 0 && (*k).scx as i32 & 7 != 0 {
                5
            } else {
                6
            }) as u32,
        );
    }
    let base: u32 = (surface.ly as i32 * 160) as u32;
    let skip: u32 = ((*k).scx as i32 & 7) as u32;
    let bg_words: u32 = if cut != 0 {
        skip.wrapping_add(cut).wrapping_add(7).wrapping_div(8)
    } else {
        0
    };
    if PIXELS {
    blit_tiles(
        surface,
        &raw const (*k).data as *const u16,
        base,
        skip,
        cut,
        left,
        right,
    );
    blit_tiles(
        surface,
        (&raw const (*k).data as *const u16).offset(bg_words as isize),
        base.wrapping_add(cut),
        first,
        160u32.wrapping_sub(cut),
        0,
        160,
    );
    }
    if (*k).count != 0 {
        let mut order: [u8; 10] = [0; 10];
        let mut i: u32 = 0;
        while i < (*k).count as u32 {
            let mut j: u32 = i;
            while j != 0
                && (*k)
                    .obj[order[j.wrapping_sub(1) as usize] as usize][0] as i32
                    > (*k).obj[i as usize][0] as i32
            {
                order[j as usize] = order[j.wrapping_sub(1) as usize];
                j = j.wrapping_sub(1);
            }
            order[j as usize] = i as u8;
            i = i.wrapping_add(1);
        }
        let mut occupied: u32 = 0;
        let mut prev: u32 = 0;
        let mut i_0: u32 = 0;
        while i_0 < (*k).count as u32 {
            let ordered_sprite: u32 = u32::from(order[i_0 as usize]);
            let s: *const u8 = &raw const *(&raw const (*k).obj as *const [u8; 4])
                .offset(ordered_sprite as isize) as *const u8;
            let right_0: u32 = *s.add(0) as u32;
            let left_0: i32 = right_0 as i32 - 8;
            let trigger: u32 = (if left_0 < 0 { 0 } else { left_0 }) as u32;
            if trigger >= 160 {
                break;
            }
            if TIMING {
            if trigger == 0 {
                if i_0 == 0 {
                    (*p).draw_x = 0;
                    (*p).window_active_line = cut == 0;
                    (*p).window_pixel_x = (if cut == 0 { first } else { 0 }) as u8;
                    dots = dots.wrapping_add(ppu_begin_object_fetches(p, ctx));
                }
            } else {
                (*p).fetched_sprite_mask =
                    ((*p).fetched_sprite_mask as u32 | (1) << ordered_sprite) as u16;
                if (*k).lcdc as i32 & 0x2 != 0 {
                    let sx: u32 = if trigger < cut {
                        trigger.wrapping_add((*k).scx as u32) & 255
                    } else {
                        first.wrapping_add(trigger).wrapping_sub(cut)
                    };
                    let tile: u32 = sx >> 3 | (if trigger < cut { 0 } else { 32 }) as u32;
                    let bit: u64 = (1) << tile;
                    if (*p).considered_bg_tiles & bit == 0 {
                        let fine: u32 = sx & 7;
                        if fine < 5 {
                            dots = dots.wrapping_add(5u32.wrapping_sub(fine));
                        }
                        (*p).considered_bg_tiles |= bit;
                    }
                    dots = dots.wrapping_add(6);
                }
            }
            }
            if PIXELS && !((*k).lcdc as i32 & 0x2 == 0 || *s.add(2) as i32 | *s.add(3) as i32 == 0) {
                let flags: u32 = *s.add(1) as u32;
                let pal: u32 = (if flags & 0x10 != 0 {
                    (*k).obp1 as i32
                } else {
                    (*k).obp0 as i32
                }) as u32;
                let delta: u32 = right_0.wrapping_sub(prev);
                occupied = if delta >= 8 { 0 } else { occupied >> delta };
                prev = right_0;
                let mut lo: u32 = *s.add(2) as u32;
                let mut hi: u32 = *s.add(3) as u32;
                if flags & 0x20 == 0 {
                    static mut reverse: [u8; 256] = [
                        0, 128, 64, 192, 32, 160, 96, 224, 16, 144, 80, 208, 48, 176, 112, 240, 8,
                        136, 72, 200, 40, 168, 104, 232, 24, 152, 88, 216, 56, 184, 120, 248, 4,
                        132, 68, 196, 36, 164, 100, 228, 20, 148, 84, 212, 52, 180, 116, 244, 12,
                        140, 76, 204, 44, 172, 108, 236, 28, 156, 92, 220, 60, 188, 124, 252, 2,
                        130, 66, 194, 34, 162, 98, 226, 18, 146, 82, 210, 50, 178, 114, 242, 10,
                        138, 74, 202, 42, 170, 106, 234, 26, 154, 90, 218, 58, 186, 122, 250, 6,
                        134, 70, 198, 38, 166, 102, 230, 22, 150, 86, 214, 54, 182, 118, 246, 14,
                        142, 78, 206, 46, 174, 110, 238, 30, 158, 94, 222, 62, 190, 126, 254, 1,
                        129, 65, 193, 33, 161, 97, 225, 17, 145, 81, 209, 49, 177, 113, 241, 9,
                        137, 73, 201, 41, 169, 105, 233, 25, 153, 89, 217, 57, 185, 121, 249, 5,
                        133, 69, 197, 37, 165, 101, 229, 21, 149, 85, 213, 53, 181, 117, 245, 13,
                        141, 77, 205, 45, 173, 109, 237, 29, 157, 93, 221, 61, 189, 125, 253, 3,
                        131, 67, 195, 35, 163, 99, 227, 19, 147, 83, 211, 51, 179, 115, 243, 11,
                        139, 75, 203, 43, 171, 107, 235, 27, 155, 91, 219, 59, 187, 123, 251, 7,
                        135, 71, 199, 39, 167, 103, 231, 23, 151, 87, 215, 55, 183, 119, 247, 15,
                        143, 79, 207, 47, 175, 111, 239, 31, 159, 95, 223, 63, 191, 127, 255,
                    ];
                    lo = reverse[lo as usize] as u32;
                    hi = reverse[hi as usize] as u32;
                }
                let mut mask: u32 = (lo | hi) & !occupied;
                occupied |= mask;
                if left_0 < 0 {
                    mask &= (255) << -left_0;
                }
                if right_0 > 160 {
                    mask &= 255 >> right_0.wrapping_sub(160);
                }
                if flags & 0x80 == 0 && left_0 >= 0 && right_0 <= 160 && mask != 0 {
                    static mut lanes: [u32; 16] = [
                        0, 0x1, 0x100, 0x101, 0x10000, 0x10001, 0x10100, 0x10101, 0x1000000,
                        0x1000001, 0x1000100, 0x1000101, 0x1010000, 0x1010001, 0x1010100,
                        0x1010101,
                    ];
                    let p1: u32 = pal >> 2 & 3;
                    let p2: u32 = pal >> 4 & 3;
                    let p3: u32 = pal >> 6;
                    let out: *mut u8 = surface.pixels
                        .offset(base as isize)
                        .offset(left_0 as isize);
                    let mut half: u32 = 0;
                    while half < 8 {
                        let m: u32 = mask >> half & 15;
                        if !(m == 0) {
                            let l: u32 = lanes[(lo >> half & 15) as usize];
                            let h: u32 = lanes[(hi >> half & 15) as usize];
                            let mut value: u32 = (l & !h)
                                .wrapping_mul(p1 as u32)
                                .wrapping_add((h & !l).wrapping_mul(p2 as u32))
                                .wrapping_add((l & h).wrapping_mul(p3 as u32));
                            let write_mask: u32 = lanes[m as usize].wrapping_mul(255);
                            // An opaque quartet replaces its destination outright.
                            let dst = out.add(half as usize).cast::<u32>();
                            if m != 15 {
                                value = dst.read_unaligned() & !write_mask | value & write_mask;
                            }
                            dst.write_unaligned(value);
                        }
                        half = half.wrapping_add(4);
                    }
                } else {
                    while mask != 0 {
                        let b: u32 = mask.trailing_zeros() as i32 as u32;
                        mask &= mask.wrapping_sub(1);
                        let x: u32 = (left_0 as u32).wrapping_add(b);
                        if flags & 0x80 != 0 {
                            let bit_0: u32 = if x < cut {
                                skip.wrapping_add(x)
                            } else {
                                first.wrapping_add(x).wrapping_sub(cut)
                            };
                            let tile_base = if x < cut { 0 } else { bg_words };
                            let index = tile_base.wrapping_add(bit_0 >> 3) as usize;
                            let tile_row_bytes: u32 = u32::from((*k).data[index]);
                            if tile_row_bytes & 0x8080 >> (bit_0 & 7) != 0 {
                                continue;
                            }
                        }
                        let raw: u32 = lo >> b & 1 | (hi >> b & 1) << 1;
                        let shade: u32 = apply_palette(raw as u8, pal as u8) as u32;
                        *surface.pixels.add(base.wrapping_add(x) as usize) = shade as u8;
                    }
                }
            }
            i_0 = i_0.wrapping_add(1);
        }
    }
    if !TIMING { return; }
    (*p).window_rendered_line = cut < 160;
    (*p).window_active_line = (*p).window_rendered_line;
    if cut < 160 {
        (*p).window_triggered = true;
    }
    (*p).window_pixel_x = first.wrapping_add(160).wrapping_sub(cut) as u8;
    (*p).draw_startup = 0;
    (*p).draw_x = 160;
    (*p).mode_cycles = dots as u32;
}
/// Copy only the sampled pixels. A partial transfer can end at any
/// byte, and a queued renderer may own either adjacent interval.
/// The decoded tile is aligned, but the framebuffer need not be.
#[inline(always)]
unsafe fn copy_tile_fragment(mut out: *mut u8, mut src: *const u8, mut n: u32) {
    if n >= 4 && (out.addr() | src.addr()) & 3 == 0 {
        out.cast::<u32>().write(src.cast::<u32>().read());
        if n == 8 {
            out.add(4).cast::<u32>().write(src.add(4).cast::<u32>().read());
            return;
        }
        src = src.add(4);
        out = out.add(4);
        n -= 4;
    }
    for i in 0..n as usize {
        out.add(i).write(src.add(i).read());
    }
}

#[inline]
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe extern "C" fn dmg_pixels(p: *mut GBPPU, ctx: *const GBContext, mut count: u32) {
    let mut x: u32 = (if (*p).window_active_line as i32 != 0 {
        (*p).window_pixel_x as i32
    } else {
        (*p).draw_x as i32 + draw_scroll(&*p) as i32
    }) as u32;
    let y: u32 = (if (*p).window_active_line as i32 != 0 {
        (*p).window_line as i32
    } else {
        (*p).ly as i32 + (*p).scy as i32
    }) as u32;
    let map: u32 = (((if (*p).window_active_line as i32 != 0 {
        get_window_tilemap_addr((*p).lcdc) as i32
    } else {
        get_bg_tilemap_addr((*p).lcdc) as i32
    }) - 0x8000) as u32)
        .wrapping_add((y & 248) << 2);
    let mut dest: u32 = ((*p).ly as u32)
        .wrapping_mul(160)
        .wrapping_add((*p).draw_x as u32);
    if flat_pixels((&raw mut (*p).framebuffer).cast::<u8>().add(dest as usize), (*p).bgp, count) {
        return;
    }
    if count >= 48 && !(*p).window_active_line && (*p).lcdc as i32 & 0x1 != 0 {
        // The caller clips at each window or sprite edge. An overlapping
        // object is at most eight pixels wide. A run this long has no
        // object overlay and no flat palette (handled above). Capture
        // tile bytes now, and only paint the exact half-open interval.
        let scroll = draw_scroll(&*p);
        let left = u32::from((*p).draw_x);
        #[cfg(raster)]
        if let Some((key, slot)) = raster::span_key((*p).ly) {
            (*key).bgp = (*p).bgp;
            (*key).scx = scroll;
            source_words(
                (&raw mut (*key).data).cast(),
                (*ctx).vram,
                (*p).lcdc,
                get_bg_tilemap_addr((*p).lcdc) as u32,
                u32::from(scroll), y, 160, u32::from((*p).ly),
            );
            raster::enqueue(Surface::live(p), left, left + count, true, slot);
            return;
        }
        let mut words: [u16; 21] = [0; 21];
        source_words(
            &raw mut words as *mut u16,
            (*ctx).vram,
            (*p).lcdc,
            get_bg_tilemap_addr((*p).lcdc) as u32,
            u32::from(scroll),
            y,
            160,
            (*p).ly as u32,
        );
        #[cfg(raster)]
        raster::finish();
        blit_tiles(
            Surface::live(p),
            &raw mut words as *mut u16,
            ((*p).ly as i32 * 160) as u32,
            u32::from(scroll & 7),
            160,
            left,
            left + count,
        );
        return;
    }
    while count != 0 {
        let mut lo: u32 = 0;
        let mut hi: u32 = 0;
        if (*p).lcdc as i32 & 0x1 != 0 {
            let tile: u8 = *(*ctx).vram.offset(map.wrapping_add(x >> 3 & 31) as isize);
            let addr: u32 = ((get_tile_data_addr((*p).lcdc, tile, false) as i32 - 0x8000) as u32)
                .wrapping_add(2u32.wrapping_mul(y & 7));
            lo = *(*ctx).vram.offset(addr as isize) as u32;
            hi = *(*ctx).vram.offset(addr.wrapping_add(1) as isize) as u32;
        }
        let row: *mut DmgTileRow = dmg_decode(p, lo, hi);
        let first: u32 = x & 7;
        let mut n: u32 = 8u32.wrapping_sub(first);
        if n > count {
            n = count;
        }
        let out = (&raw mut (*p).framebuffer).cast::<u8>().add(dest as usize);
        let src = (&raw const (*row).shades).cast::<u8>().add(first as usize);
        copy_tile_fragment(out, src, n);
        dest = dest.wrapping_add(n);
        x = x.wrapping_add(n);
        count = count.wrapping_sub(n);
    }
}
#[inline]
unsafe extern "C" fn dmg_advance(p: *mut GBPPU, ctx: *mut GBContext, mut dots: u32) -> u32 {
    if (*p).visible_mode as i32 != PPU_MODE_DRAW as i32
        || !(*ctx).ppu_trace_file.is_null()
        || (*ctx).config.model != GB_MODEL_DMG
        || (*ctx).vram.is_null()
    {
        return 0;
    }
    if (*p).draw_startup as i32 != 0 || (*p).draw_stall as i32 != 0 {
        let count: *mut u8 = if (*p).draw_startup as i32 != 0 {
            &raw mut (*p).draw_startup
        } else {
            &raw mut (*p).draw_stall
        };
        if dots > *count as u32 {
            dots = *count as u32;
        }
        *count = (*count as u32).wrapping_sub(dots) as u8;
        return dots;
    }
    let x: i32 = (*p).draw_x as i32;
    // A plain background run can consume dot 159 too. Keep the scalar
    // boundary for window starts, objects and changes to the fine scroll.
    let plain = (*p).visible_sprite_count == 0
        && !(*p).window_active_line
        && (*p).lcdc & 0x21 == 1
        && draw_scroll(&*p) == (*p).scx
        && (*p).ly < 144;
    let limit = if plain { 160 } else { 159 };
    if x >= limit {
        return 0;
    }
    let mut end = (x as u32).saturating_add(dots).min(limit as u32);
    if !(*p).window_active_line
        && (*p).window_y_triggered as i32 != 0
        && (*p).lcdc as i32 & 0x20 != 0
        && (*p).lcdc as i32 & 0x1 != 0
    {
        let wx: i32 = if ((*p).wx as i32) < 7 {
            0
        } else {
            (*p).wx as i32 - 7
        };
        if wx >= x && (wx as u32) < end {
            end = wx as u32;
        }
    }
    let mut sprite: i32 = -(1);
    let mut i: u32 = 0;
    while i < (*p).visible_sprite_count as u32 {
        let sprite_left_x: i32 = i32::from((*p).visible_sprite_x[i as usize]) - 8;
        let start: i32 = if sprite_left_x < 0 { 0 } else { sprite_left_x };
        if (*p).fetched_sprite_mask as u32 & (1) << i == 0 && start >= x && (start as u32) < end {
            end = start as u32;
        }
        if (*p).lcdc as i32 & 0x2 != 0 && sprite_left_x <= x && sprite_left_x + 8 > x {
            if sprite >= 0 {
                return 0;
            }
            sprite = i as i32;
            if end > (sprite_left_x + 8) as u32 {
                end = (sprite_left_x + 8) as u32;
            }
        }
        i = i.wrapping_add(1);
    }
    dots = end.wrapping_sub(x as u32);
    if dots == 0 {
        return 0;
    }
    if ((*p).ly as i32) < 144 && !(*p).window_active_line && (*p).visible_sprite_count == 0 {
        let prev: *const LineResult =
            (&raw mut saved_lines as *mut LineResult).offset((*p).ly as i32 as isize);
        if (*prev).partial as i32 != 0
            && ctx == tracked_video as *mut GBContext
            && clean[((*p).ly as i32 >> 5) as usize] & (1) << ((*p).ly as i32 & 31) != 0
            && (*prev).key.scx as i32 == (*p).scx as i32
            && line_scy[(*p).ly as usize] as i32 == (*p).scy as i32
            && (*prev).key.lcdc as i32 == (*p).lcdc as i32
            && (*prev).key.bgp as i32 == (*p).bgp as i32
        {
            (*p).draw_x = end as u16;
            return dots;
        }
    }
    #[cfg(dual_probe)]
    { raster::PARTIAL = raster::PARTIAL.wrapping_add(dots); }
    dmg_pixels(p, ctx, dots);
    if sprite >= 0 {
        #[rustfmt::skip]
        let offset = (4
            * (*p).visible_sprite_indices[sprite as usize] as i32) as u32;
        let mut tile: u32 = *(*ctx).oam.offset(offset.wrapping_add(2) as isize) as u32;
        let flags: u32 = *(*ctx).oam.offset(offset.wrapping_add(3) as isize) as u32;
        #[rustfmt::skip]
        let mut line = ((*p).ly as i32 + 16
            - (*p).visible_sprite_y[sprite as usize] as i32) as u32;
        if (*p).line_sprite_height as i32 == 16 {
            tile &= 254;
        }
        if flags & 0x40 != 0 {
            line = (((*p).line_sprite_height as i32 - 1) as u32).wrapping_sub(line);
        }
        let addr: u32 = 16u32
            .wrapping_mul(tile)
            .wrapping_add(2u32.wrapping_mul(line));
        let lo: u32 = *(*ctx).vram.offset(addr as isize) as u32;
        let hi: u32 = *(*ctx).vram.offset(addr.wrapping_add(1) as isize) as u32;
        let pal: u32 = (if flags & 0x10 != 0 {
            (*p).obp1 as i32
        } else {
            (*p).obp0 as i32
        }) as u32;
        let win: u32 = (*p).window_pixel_x as u32;

        let mut j: u32 = 0;
        while j < dots {
            let mut bit: u32 = (x as u32)
                .wrapping_add(j)
                .wrapping_add(8)
                .wrapping_sub((*p).visible_sprite_x[sprite as usize] as u32);
            if flags & 0x20 == 0 {
                bit = 7u32.wrapping_sub(bit);
            }
            let raw: u32 = lo >> bit & 1 | (hi >> bit & 1) << 1;
            match raw {
                0 => {}
                _ => {
                    let hidden = if flags & 0x80 != 0 {
                        (*p).draw_x = (x as u32).wrapping_add(j) as u16;
                        (*p).window_pixel_x = win.wrapping_add(j) as u8;
                        ppu_fetch_background_dot(p, ctx).raw_color != 0
                    } else {
                        false
                    };
                    if !hidden {
                        let dest = (((*p).ly as i32 * 160 + x) as u32).wrapping_add(j);
                        let shade = apply_palette(raw as u8, pal as u8);
                        *(&raw mut (*p).framebuffer).cast::<u8>().add(dest as usize) = shade;
                    }
                }
            }
            j = j.wrapping_add(1);
        }
        (*p).window_pixel_x = win as u8;
    }
    (*p).draw_x = end as u16;
    if (*p).window_active_line {
        (*p).window_pixel_x = ((*p).window_pixel_x as u32).wrapping_add(dots) as u8;
    }
    return dots;
}
/// A DMG fetch penalty depends on ordered X coordinates, scroll and the
/// window trigger. Tile contents, palette and Y do not enter the timing
/// calculation. Read only a completed line. The worker may read it too.
#[cfg(raster)]
#[inline(always)]
unsafe fn reuse_fetch_timing(p: *mut GBPPU, key: &LineKey) -> bool {
    if key.count == 0 || (*p).ly == 0 || (*p).ly >= 144 {
        return false;
    }
    let above = &*(&raw const saved_lines).cast::<LineResult>().add((*p).ly as usize - 1);
    let old = &above.key;
    if above.dots == 0 || old.count != key.count || old.scx != key.scx
        || old.lcdc != key.lcdc || old.wx != key.wx || old.wy_trigger != key.wy_trigger
        || (*p).draw_startup != 12 + (key.scx & 7)
    {
        return false;
    }
    for i in 0..key.count as usize {
        if old.obj[i][0] != key.obj[i][0] {
            return false;
        }
    }
    (*p).mode_cycles = u32::from(above.dots);
    (*p).fetched_sprite_mask = above.mask;
    (*p).considered_bg_tiles = above.tiles;
    (*p).window_rendered_line = above.window;
    (*p).window_active_line = above.window;
    (*p).window_triggered |= above.window;
    (*p).window_pixel_x = above.window_x;
    (*p).draw_startup = 0;
    (*p).draw_x = 160;
    true
}

#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn complete_row(ppu: *mut GBPPU, ctx: *mut GBContext, r: *mut LineResult) {
    let y: u32 = (*ppu).ly as u32;
    let bit: u32 = (1) << (y & 31);
    let valid: *mut u32 = (&raw mut clean as *mut u32).offset((y >> 5) as isize);
    let mut bg: bool = ctx == tracked_video as *mut GBContext
        && *valid & bit as u32 != 0
        && (*r).dots as i32 != 0
        && (*r).key.lcdc as i32 == (*ppu).lcdc as i32
        && ((*r).key.scx as i32 == (*ppu).scx as i32
            || (*ppu).lcdc as i32 & 0x20 == 0
            || !(*ppu).window_y_triggered
            || (*ppu).wx as i32 > 166)
        && line_scy[y as usize] as i32 == (*ppu).scy as i32
        && (*r).key.wx as i32 == (*ppu).wx as i32
        && (*r).key.wy_trigger as i32 == (*ppu).window_y_triggered as i32
        && line_win[y as usize] as i32 == (*ppu).window_line as i32;
    let delta: u32 = (((*ppu).scx as i32 >> 3) - ((*r).key.scx as i32 >> 3) & 31) as u32;
    if delta != 0 && ((*ppu).lcdc as i32 & 0x1 == 0 || delta != 1 && delta != 31) {
        bg = false;
    }
    if bg
        && (*r).key.scx == (*ppu).scx
        && (*r).key.bgp == (*ppu).bgp
        && same_objects(ppu, ctx, &raw const (*r).key)
    {
        (*ppu).draw_startup = 0;
        (*ppu).draw_x = 160;
        (*ppu).mode_cycles = (*r).dots as u32;
        (*ppu).fetched_sprite_mask = (*r).mask;
        (*ppu).considered_bg_tiles = (*r).tiles;
        if (*r).window {
            (*ppu).window_rendered_line = true;
            (*ppu).window_active_line = (*ppu).window_rendered_line;
            (*ppu).window_triggered = true;
            (*ppu).window_pixel_x = (*r).window_x;
        }
        return;
    }
    // Only materialize a second key when the previous one can still
    // match or is needed for clipping the old and new sprite footprints.
    // Both branches initialize the entire key before describe_objects.
    let mut scratch = core::mem::MaybeUninit::<LineKey>::uninit();
    let key = scratch.as_mut_ptr();
    let different = (*r).dots == 0 || (*r).key.scx != (*ppu).scx
        || (!bg && ((*r).key.bgp != (*ppu).bgp
            || (*r).key.lcdc != (*ppu).lcdc
            || (*r).key.count != (*ppu).visible_sprite_count));
    let active = if different { &raw mut (*r).key } else { key };
    if bg {
        if active == key {
            key.write((*r).key);
        }
        if delta != 0 {
            let edge: u32 = (if delta == 1 { 20 } else { 0 }) as u32;
            slide_tiles(&mut (*active).data, edge == 0);
            source_words(
                (&raw mut (*active).data as *mut u16).offset(edge as isize),
                (*ctx).vram,
                (*ppu).lcdc,
                get_bg_tilemap_addr((*ppu).lcdc) as u32,
                ((*ppu).scx as u32).wrapping_add(8u32.wrapping_mul(edge)),
                y.wrapping_add((*ppu).scy as u32),
                1,
                y,
            );
        }
        (*active).scx = (*ppu).scx;
        (*active).bgp = (*ppu).bgp;
        (*active).obp0 = (*ppu).obp0;
        (*active).obp1 = (*ppu).obp1;
        (*active).count = (*ppu).visible_sprite_count;
    } else {
        describe_line(active, ppu, ctx);
        line_scy[y as usize] = (*ppu).scy;
        line_win[y as usize] = (*ppu).window_line;
        if ctx == tracked_video as *mut GBContext {
            *valid = (*valid as u32 | bit) as u32;
        } else {
            *valid = (*valid as u32 & !bit) as u32;
        }
    }
    describe_objects(active, ppu, ctx);
    // A valid background already failed the exact object or palette
    // comparison above. Rechecking the whole key cannot produce a hit.
    if !(active == key && !bg
        && memcmp(
            &raw mut (*r).key as *const ::core::ffi::c_void,
            key as *const ::core::ffi::c_void,
            ::core::mem::size_of::<LineKey>() as usize,
        ) == 0)
    {
        let mut left: u32 = 0;
        let mut right: u32 = 160;
        if active == key
            && bg as i32 != 0
            && (*key).scx as i32 == (*r).key.scx as i32
            && (*key).bgp as i32 == (*r).key.bgp as i32
            && ((*key).lcdc as i32 & 0x20 == 0 || (*key).wy_trigger == 0 || (*key).wx as i32 > 166)
        {
            let mut low: u32 = 168;
            let mut high: u32 = 0;
            let mut j: u32 = 0;
            while j < 2 {
                let line: *const LineKey = if j != 0 {
                    key
                } else {
                    &raw mut (*r).key
                };
                let mut i: u32 = 0;
                while i < (*line).count as u32 {
                    let sprite_edge: u32 = u32::from((*line).obj[i as usize][0]);
                    if sprite_edge < low {
                        low = sprite_edge;
                    }
                    if sprite_edge > high {
                        high = sprite_edge;
                    }
                    i = i.wrapping_add(1);
                }
                j = j.wrapping_add(1);
            }
            if low < 168 && high != 0 {
                left = if low > 8 { low.wrapping_sub(8) } else { 0 };
                right = if high < 160 { high } else { 160 };
            }
        }
        if active == key {
            (*r).key = key.read();
        }
        ink_dirty(y);
        let surface = Surface::live(ppu);
        #[cfg(raster)]
        if !reuse_fetch_timing(ppu, &*active) {
            render_transfer::<true, false>(surface, ppu, ctx, active, left, right);
        }
        #[cfg(not(raster))]
        render_transfer::<true, true>(surface, ppu, ctx, active, left, right);
        #[cfg(raster)]
        raster::push(surface, left, right, false);
        (*r).dots = (*ppu).mode_cycles as u16;
        (*r).mask = (*ppu).fetched_sprite_mask;
        (*r).tiles = (*ppu).considered_bg_tiles;
        (*r).window = (*ppu).window_active_line;
        (*r).window_x = (*ppu).window_pixel_x;
        return;
    }
    (*ppu).draw_startup = 0;
    (*ppu).draw_x = 160;
    (*ppu).mode_cycles = (*r).dots as u32;
    (*ppu).fetched_sprite_mask = (*r).mask;
    (*ppu).considered_bg_tiles = (*r).tiles;
    if (*r).window {
        (*ppu).window_rendered_line = true;
        (*ppu).window_active_line = (*ppu).window_rendered_line;
        (*ppu).window_triggered = true;
        (*ppu).window_pixel_x = (*r).window_x;
    }
}
// A single call may end between the internal and visible mode edges.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ScanlineStep {
    Wait,
    AdvanceOam,
    AdvanceHBlank,
    FinishDraw,
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn ppu_tick(ppu: *mut GBPPU, ctx: *mut GBContext, mut cycles: u32) {
    gbrt_note_ppu_tick(
        ctx,
        if (*ppu).lcdc as i32 & 0x80 != 0 {
            cycles
        } else {
            0
        },
    );
    if (*ppu).lcdc as i32 & 0x80 == 0 {
        return;
    }
    line_objects.active = cycles >= 350 && (*ctx).config.model == GB_MODEL_DMG;
    if line_objects.active {
        index_objects(ppu, ctx);
    }
    if line_owner != ppu as *const GBPPU {
    #[cfg(raster)]
    raster::finish();
        ink_refresh();
        memset(
            &raw mut clean as *mut u32 as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[u32; 5]>() as usize,
        );
        memset(
            &raw mut saved_lines as *mut LineResult as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[LineResult; 144]>() as usize,
        );
        line_owner = ppu;
    }
    if (*ppu).mode == PPU_MODE_DRAW && ((*ppu).ly as i32) < 144 {
        saved_lines[(*ppu).ly as usize].dots = 0;
    }
    while cycles > 0 {
        let mut run: u32 = 0;
        let mut previous_draw_x: u16 = 0;
        let mut transfer_complete: bool = false;
        let mut phase: ScanlineStep;
        match (*ppu).mode {
            PPU_MODE_OAM => {
                if cycles >= 456
                    && (*ppu).mode_cycles == 0
                    && ((*ppu).scanline as i32) < 143
                    && (*ppu).ly as i32 == (*ppu).scanline as i32
                    && (*ppu).lcd_startup_phase == 0
                    && (*ctx).config.model == GB_MODEL_DMG
                    && (*ctx).ppu_trace_file.is_null()
                    && (*ppu).stat as i32 & 0x78 == 0
                    && !(*ppu).vblank_oam_irq_source
                {
                    if ctx == tracked_video as *mut GBContext && line_objects.active as i32 != 0 {
                        if cycles >= 912
                            && (*ppu).lcdc & 0x21 == 0x21
                            && (*ppu).window_y_triggered
                            && (*ppu).wx <= 166
                            && !(*ctx).vram.is_null()
                        {
                            cycles -= window_lines(ppu, ctx, cycles);
                        }
                        let mut y: u32 = (*ppu).scanline as u32;
                        while cycles >= 912 && y < 142 && y != (*ppu).wy as u32 {
                            let line: *mut LineResult =
                                (&raw mut saved_lines as *mut LineResult).offset(y as isize);
                            if line_objects.count[y as usize] != 0 {
                                if (*ctx).vram.is_null()
                                    || (*ppu).lcdc as i32 & 0x20 != 0
                                        && (*ppu).window_y_triggered as i32 != 0
                                        && (*ppu).wx as i32 <= 166
                                {
                                    break;
                                }
                                (*ppu).scanline = y as u8;
                                (*ppu).ly = (*ppu).scanline;
                                ppu_begin_dot_transfer(ppu, ctx);
                                (*line).partial = false;
                                complete_row(ppu, ctx, line);
                                (*ppu).mode_cycles = 0;
                                cycles = cycles.wrapping_sub(456);
                                y = y.wrapping_add(1);
                            } else {
                                let k: *mut LineKey = &raw mut (*line).key;
                                let bit: u32 = (1) << (y & 31);
                                let same: bool = clean[(y >> 5) as usize] & bit as u32 != 0
                                    && (*line).dots as i32 != 0
                                    && !(*line).window
                                    && (*k).count == 0
                                    && (*k).lcdc as i32 == (*ppu).lcdc as i32
                                    && (*k).wx as i32 == (*ppu).wx as i32
                                    && (*k).wy_trigger as i32 == (*ppu).window_y_triggered as i32
                                    && line_scy[y as usize] as i32 == (*ppu).scy as i32
                                    && line_win[y as usize] as i32 == (*ppu).window_line as i32;
                                if !same
                                    || (*k).scx as i32 != (*ppu).scx as i32
                                    || (*k).bgp as i32 != (*ppu).bgp as i32
                                {
                                    if (*ctx).vram.is_null()
                                        || (*ppu).lcdc as i32 & 0x1 == 0
                                        || (*ppu).lcdc as i32 & 0x20 != 0
                                            && (*ppu).window_y_triggered as i32 != 0
                                            && (*ppu).wx as i32 <= 166
                                    {
                                        break;
                                    }
                                    (*ppu).ly = y as u8;
                                    let delta: u32 =
                                        (((*ppu).scx as i32 >> 3) - ((*k).scx as i32 >> 3) & 31)
                                            as u32;
                                    if !same || delta != 0 && delta != 1 && delta != 31 {
                                        (*ppu).visible_sprite_count = 0;
                                        describe_line(k, ppu, ctx);
                                        line_scy[y as usize] = (*ppu).scy;
                                        line_win[y as usize] = (*ppu).window_line;
                                        clean[(y >> 5) as usize] =
                                            (clean[(y >> 5) as usize] as u32 | bit) as u32;
                                    } else if delta != 0 {
                                        let edge: u32 = (if delta == 1 { 20 } else { 0 }) as u32;
                                        slide_tiles(&mut (*k).data, edge == 0);
                                        source_words(
                                            (&raw mut (*k).data as *mut u16).offset(edge as isize),
                                            (*ctx).vram,
                                            (*ppu).lcdc,
                                            get_bg_tilemap_addr((*ppu).lcdc) as u32,
                                            ((*ppu).scx as u32)
                                                .wrapping_add(8u32.wrapping_mul(edge)),
                                            y.wrapping_add((*ppu).scy as u32),
                                            1,
                                            y,
                                        );
                                    }
                                    (*k).scx = (*ppu).scx;
                                    (*k).bgp = (*ppu).bgp;
                                    ink_dirty(y);
                                    #[cfg(raster)]
                                    raster::push(Surface::live(ppu), 0, 160, true);
                                    #[cfg(not(raster))]
                                    blit_tiles(
                                        Surface::live(ppu),
                                        &raw mut (*k).data as *mut u16,
                                        y.wrapping_mul(160),
                                        ((*ppu).scx as i32 & 7) as u32,
                                        160,
                                        0,
                                        160,
                                    );
                                    (*line).dots = (172 + ((*ppu).scx as i32 & 7)) as u16;
                                    (*line).window_x = 0;
                                    (*line).tiles = (*line).window_x as u64;
                                    (*line).mask = (*line).tiles as u16;
                                    (*line).partial = false;
                                    (*line).window = (*line).partial;
                                }
                                y = y.wrapping_add(1);
                                cycles = cycles.wrapping_sub(456);
                            }
                        }
                        (*ppu).scanline = y as u8;
                        (*ppu).ly = (*ppu).scanline;
                    }
                    (*ppu).visible_mode = PPU_MODE_OAM as u8;
                }
                // Cross both early OAM edges in one CPU update when
                // interrupts are masked and no observer can see dot 3.
                if (*ppu).visible_mode == PPU_MODE_HBLANK as u8
                    && (*ppu).mode_cycles < 4 && cycles >= 4 - (*ppu).mode_cycles
                    && (*ppu).stat & 0x78 == 0 && (*ctx).ppu_trace_file.is_null()
                    && (*ctx).config.model == GB_MODEL_DMG
                {
                    if (*ppu).stat_irq_mode != PPU_MODE_OAM as u8 {
                        (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
                        (*ppu).stat_irq_state = false;
                    }
                    (*ppu).visible_mode = PPU_MODE_OAM as u8;
                    update_stat(ppu, ctx);
                    phase = ScanlineStep::AdvanceOam;
                } else if (*ppu).visible_mode as i32 == PPU_MODE_HBLANK as i32 && (*ppu).mode_cycles < 4 {
                    let next_event: u32 = if (*ppu).stat_irq_mode as i32 != PPU_MODE_OAM as i32 {
                        3
                    } else {
                        4
                    };
                    let remaining: u32 = next_event.wrapping_sub((*ppu).mode_cycles);
                    let step: u32 = cycles.min(remaining);
                    (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step);
                    cycles = cycles.wrapping_sub(step);
                    if (*ppu).mode_cycles < next_event {
                        phase = ScanlineStep::Wait;
                    } else if (*ppu).mode_cycles == 3
                        && (*ppu).stat_irq_mode as i32 != PPU_MODE_OAM as i32
                    {
                        (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
                        check_stat_interrupt(
                            ppu,
                            ctx,
                            b"oam-irq-early\0" as *const u8 as *const ::core::ffi::c_char,
                        );
                        phase = ScanlineStep::Wait;
                    } else if (*ppu).mode_cycles == 4 {
                        (*ppu).visible_mode = PPU_MODE_OAM as u8;
                        update_stat(ppu, ctx);
                        phase = ScanlineStep::Wait;
                    } else {
                        phase = ScanlineStep::AdvanceOam;
                    }
                } else {
                    phase = ScanlineStep::AdvanceOam;
                }
                match phase {
                    ScanlineStep::Wait => {}
                    _ => {
                        let remaining_0: u32 = 80u32.wrapping_sub((*ppu).mode_cycles);
                        let step_0: u32 = cycles.min(remaining_0);
                        (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step_0);
                        cycles = cycles.wrapping_sub(step_0);
                        if (*ppu).mode_cycles < 80 {
                            phase = ScanlineStep::Wait;
                        } else {
                            (*ppu).mode = PPU_MODE_DRAW;
                            (*ppu).stat_irq_mode = PPU_MODE_DRAW as u8;
                            ppu_begin_dot_transfer(ppu, ctx);
                            update_stat(ppu, ctx);
                            check_stat_interrupt(
                                ppu,
                                ctx,
                                b"oam->draw\0" as *const u8 as *const ::core::ffi::c_char,
                            );
                            let r: *mut LineResult = (&raw mut saved_lines as *mut LineResult)
                                .offset((*ppu).ly as isize)
                                as *mut LineResult;
                            (*r).partial = false;
                            if cycles
                                >= 166u32
                                    .wrapping_add((*ppu).draw_startup as u32)
                                    .wrapping_add(
                                        11u32.wrapping_mul((*ppu).visible_sprite_count as u32),
                                    )
                                && (*ctx).ppu_trace_file.is_null()
                                && !(*ctx).vram.is_null()
                                && (*ctx).config.model == GB_MODEL_DMG
                            {
                                (*ppu).mode_cycles = 3;
                                (*ppu).visible_mode = PPU_MODE_DRAW as u8;
                                update_stat(ppu, ctx);
                                complete_row(ppu, ctx, r);
                                cycles = cycles.wrapping_sub((*r).dots as u32);
                                phase = ScanlineStep::FinishDraw;
                            } else {
                                (*r).partial = (*r).dots as i32 != 0
                                    && !(*r).window
                                    && (*r).key.count == 0
                                    && (*ppu).visible_sprite_count == 0
                                    && ctx == tracked_video as *mut GBContext;
                                (*r).dots = 0;
                                phase = ScanlineStep::Wait;
                            }
                        }
                    }
                }
            }
            PPU_MODE_DRAW => {
                ink_dirty((*ppu).ly as u32);
                if (*ppu).visible_mode as i32 != PPU_MODE_DRAW as i32
                    && (*ppu).mode_cycles < 3
                    && (*ppu).draw_startup as i32 >= 3
                    && (*ctx).ppu_trace_file.is_null()
                    && (*ctx).config.model == GB_MODEL_DMG
                {
                    // No pixel or fetch is observable until startup
                    // completes. Preserve the visible mode transition at
                    // dot three even when the CPU stops partway through.
                    let step = cycles.min(u32::from((*ppu).draw_startup));
                    (*ppu).draw_startup -= step as u8;
                    (*ppu).mode_cycles += step;
                    cycles -= step;
                    if (*ppu).mode_cycles >= 3 {
                        (*ppu).visible_mode = PPU_MODE_DRAW as u8;
                        update_stat(ppu, ctx);
                    }
                    phase = ScanlineStep::Wait;
                } else {
                    run = dmg_advance(ppu, ctx, cycles as u32);
                    if run != 0 {
                        (*ppu).mode_cycles = ((*ppu).mode_cycles as u32).wrapping_add(run) as u32;
                        cycles = (cycles as u32).wrapping_sub(run) as u32;
                        phase = if (*ppu).draw_x == 160 {
                            ScanlineStep::FinishDraw
                        } else {
                            ScanlineStep::Wait
                        };
                    } else {
                        previous_draw_x = (*ppu).draw_x;
                        (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(1);
                        cycles = cycles.wrapping_sub(1);
                        if (*ppu).visible_mode as i32 != PPU_MODE_DRAW as i32
                            && (*ppu).mode_cycles >= 3
                        {
                            (*ppu).visible_mode = PPU_MODE_DRAW as u8;
                            update_stat(ppu, ctx);
                        }
                        transfer_complete = ppu_draw_one_dot(ppu, ctx);
                        gbrt_note_ppu_draw_dot(ctx, (*ppu).draw_x as i32 != previous_draw_x as i32);
                        if !transfer_complete {
                            phase = ScanlineStep::Wait;
                        } else {
                            phase = ScanlineStep::FinishDraw;
                        }
                    }
                }
            }
            PPU_MODE_HBLANK => {
                if (*ppu).visible_mode as i32 == PPU_MODE_DRAW as i32 && (*ppu).mode_cycles < 1 {
                    let step_2: u32 = if cycles > 0 { 1 } else { 0 };
                    (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step_2);
                    cycles = cycles.wrapping_sub(step_2);
                    if !((*ppu).mode_cycles < 1) {
                        (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
                        update_stat(ppu, ctx);
                    }
                } else if (*ppu).lcd_startup_phase as i32 == LCD_STARTUP_MODE0 as i32 {
                    let remaining_1: u32 = 83u32.wrapping_sub((*ppu).mode_cycles);
                    let step_3: u32 = cycles.min(remaining_1);
                    (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step_3);
                    cycles = cycles.wrapping_sub(step_3);
                    if !((*ppu).mode_cycles < 83) {
                        (*ppu).mode = PPU_MODE_DRAW;
                        (*ppu).visible_mode = PPU_MODE_DRAW as u8;
                        (*ppu).stat_irq_mode = PPU_MODE_DRAW as u8;
                        (*ppu).mode_cycles = 0;
                        (*ppu).lcd_startup_phase = LCD_STARTUP_DRAW as u8;
                        ppu_begin_dot_transfer(ppu, ctx);
                        saved_lines[(*ppu).ly as usize].dots = 0;
                        saved_lines[(*ppu).ly as usize].partial = false;
                        update_stat(ppu, ctx);
                        check_stat_interrupt(
                            ppu,
                            ctx,
                            b"lcd-startup-draw\0" as *const u8 as *const ::core::ffi::c_char,
                        );
                    }
                } else {
                    let entering_vblank: bool = ((*ppu).scanline as u32).wrapping_add(1) == 144;
                    let early_oam_edge: bool = (*ppu).lcd_startup_phase as i32
                        == LCD_STARTUP_NONE as i32
                        && !entering_vblank
                        && (*ppu).hblank_length as u32 > 0
                        && (*ppu).mode_cycles < ((*ppu).hblank_length as u32).wrapping_sub(1);
                    let cgb_vblank_oam_edge: bool = entering_vblank as i32 != 0
                        && ppu_is_cgb_hardware(ctx) as i32 != 0
                        && (*ppu).hblank_length as u32 >= 4
                        && (*ppu).mode_cycles < ((*ppu).hblank_length as u32).wrapping_sub(4);
                    let mut next_event_0: u32 = (*ppu).hblank_length as u32;
                    if early_oam_edge as i32 != 0
                        && ((*ppu).hblank_length as u32).wrapping_sub(1) < next_event_0
                    {
                        next_event_0 = ((*ppu).hblank_length as u32).wrapping_sub(1) as u32;
                    }
                    if cgb_vblank_oam_edge as i32 != 0
                        && ((*ppu).hblank_length as u32).wrapping_sub(4) < next_event_0
                    {
                        next_event_0 = ((*ppu).hblank_length as u32).wrapping_sub(4) as u32;
                    }
                    if (*ppu).mode_cycles < next_event_0 {
                        let remaining_2: u32 = next_event_0.wrapping_sub((*ppu).mode_cycles);
                        let step_4: u32 = cycles.min(remaining_2);
                        (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step_4);
                        cycles = cycles.wrapping_sub(step_4);
                        if (*ppu).mode_cycles < next_event_0 {
                            phase = ScanlineStep::Wait;
                        } else {
                            phase = ScanlineStep::AdvanceHBlank;
                        }
                    } else {
                        phase = ScanlineStep::AdvanceHBlank;
                    }
                    match phase {
                        ScanlineStep::Wait => {}
                        _ => {
                            if early_oam_edge as i32 != 0
                                && (*ppu).mode_cycles
                                    == ((*ppu).hblank_length as u32).wrapping_sub(1)
                            {
                                (*ppu).ly = ((*ppu).scanline as u32).wrapping_add(1) as u8;
                                update_stat_deferring_lyc_rise(ppu, ctx);
                                (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
                                check_stat_interrupt(
                                    ppu,
                                    ctx,
                                    b"oam-irq-early\0" as *const u8 as *const ::core::ffi::c_char,
                                );
                            } else if cgb_vblank_oam_edge as i32 != 0
                                && (*ppu).mode_cycles
                                    == ((*ppu).hblank_length as u32).wrapping_sub(4)
                            {
                                (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
                                check_stat_interrupt(
                                    ppu,
                                    ctx,
                                    b"vblank-oam-cgb-early\0" as *const u8
                                        as *const ::core::ffi::c_char,
                                );
                            } else {
                                (*ppu).mode_cycles = 0;
                                (*ppu).scanline = (*ppu).scanline.wrapping_add(1);
                                (*ppu).ly = (*ppu).scanline;
                                if (*ppu).lcd_startup_phase as i32 == LCD_STARTUP_HBLANK as i32 {
                                    (*ppu).mode = PPU_MODE_OAM;
                                    (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
                                    (*ppu).stat_irq_mode = PPU_MODE_HBLANK as u8;
                                    (*ppu).lcd_startup_phase = LCD_STARTUP_NONE as i32 as u8;
                                    update_stat_deferring_lyc_rise(ppu, ctx);
                                    check_stat_interrupt(
                                        ppu,
                                        ctx,
                                        b"lcd-startup-line1\0" as *const u8
                                            as *const ::core::ffi::c_char,
                                    );
                                } else {
                                    if (*ppu).ly as i32 >= 144 {
                                        (*ppu).mode = PPU_MODE_VBLANK;
                                        (*ppu).visible_mode = PPU_MODE_VBLANK as u8;
                                        (*ppu).stat_irq_mode = PPU_MODE_VBLANK as u8;
                                        (*ppu).vblank_oam_irq_source = !ppu_is_cgb_hardware(ctx);
                                        if !(*ppu).frame_ready {
                                            convert_to_rgb(ppu);
                                            (*ppu).frame_ready = true;
                                            (*ctx).frame_done = 1;
                                        }
                                        let ref mut fresh0 = *(*ctx).io.add(0xf);
                                        *fresh0 = (*fresh0 as i32 | 0x1) as u8;
                                    } else {
                                        (*ppu).mode = PPU_MODE_OAM;
                                        (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
                                        if (*ppu).stat_irq_mode as i32 != PPU_MODE_OAM as i32 {
                                            (*ppu).stat_irq_mode = PPU_MODE_HBLANK as u8;
                                        }
                                    }
                                    if (*ppu).mode == PPU_MODE_OAM
                                        && (*ppu).visible_mode as i32 == PPU_MODE_HBLANK as i32
                                    {
                                        update_stat_deferring_lyc_rise(ppu, ctx);
                                    } else {
                                        update_stat(ppu, ctx);
                                    }
                                    check_stat_interrupt(
                                        ppu,
                                        ctx,
                                        b"hblank->next\0" as *const u8
                                            as *const ::core::ffi::c_char,
                                    );
                                    if (*ppu).vblank_oam_irq_source {
                                        (*ppu).vblank_oam_irq_source = false;
                                        check_stat_interrupt(
                                            ppu,
                                            ctx,
                                            b"vblank-oam-dmg-end\0" as *const u8
                                                as *const ::core::ffi::c_char,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                phase = ScanlineStep::Wait;
            }
            PPU_MODE_VBLANK => {
                let mut next_event_1: u32 = 456;
                if (*ppu).scanline as i32 == 153 && (*ppu).mode_cycles < 4 {
                    next_event_1 = 4;
                }
                let remaining_3: u32 = next_event_1.wrapping_sub((*ppu).mode_cycles);
                let step_5: u32 = cycles.min(remaining_3);
                (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step_5);
                cycles = cycles.wrapping_sub(step_5);
                if (*ppu).mode_cycles < next_event_1 {
                    phase = ScanlineStep::Wait;
                } else {
                    if (*ppu).scanline as i32 == 153 && (*ppu).mode_cycles == 4 {
                        (*ppu).ly = 0;
                        update_stat(ppu, ctx);
                        check_stat_interrupt(
                            ppu,
                            ctx,
                            b"ly153-dot4\0" as *const u8 as *const ::core::ffi::c_char,
                        );
                    } else {
                        (*ppu).mode_cycles = 0;
                        if (*ppu).scanline as i32 == 153 {
                            (*ppu).scanline = 0;
    #[cfg(raster)]
    raster::finish();
                            (*ppu).ly = 0;
                            (*ppu).window_line = 0;
                            (*ppu).window_triggered = false;
                            (*ppu).window_y_triggered = false;
                            (*ppu).window_active_line = false;
                            (*ppu).window_rendered_line = false;
                            (*ppu).mode = PPU_MODE_OAM;
                            (*ppu).visible_mode = PPU_MODE_OAM as u8;
                            (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
                        } else {
                            (*ppu).scanline = (*ppu).scanline.wrapping_add(1);
                            (*ppu).ly = (*ppu).scanline;
                            (*ppu).visible_mode = PPU_MODE_VBLANK as u8;
                            (*ppu).stat_irq_mode = PPU_MODE_VBLANK as u8;
                        }
                        update_stat(ppu, ctx);
                        check_stat_interrupt(
                            ppu,
                            ctx,
                            b"vblank->next\0" as *const u8 as *const ::core::ffi::c_char,
                        );
                    }
                    phase = ScanlineStep::Wait;
                }
            }
            _ => {
                phase = ScanlineStep::Wait;
            }
        }
        match phase {
            ScanlineStep::FinishDraw => {
                (*ppu).mode3_length = (*ppu).mode_cycles as u16;
                if (*ppu).lcd_startup_phase as i32 == LCD_STARTUP_DRAW as i32 {
                    // The LCD enable strobe precedes the old end-of-write point by
                    // four dots. Include the strobe interval in both line budgets.
                    let used = 83 + u32::from((*ppu).mode3_length);
                    (*ppu).hblank_length = (if used < 456 {
                        456u32.wrapping_sub(used) as u16 as i32
                    } else {
                        0
                    }) as u16;
                    (*ppu).lcd_startup_phase = LCD_STARTUP_HBLANK as u8;
                } else {
                    (*ppu).hblank_length = (if ((*ppu).mode3_length as i32) < 456 - 80 {
                        (456 - 80 - (*ppu).mode3_length as i32) as u16 as i32
                    } else {
                        0
                    }) as u16;
                }
                if (*ppu).window_rendered_line {
                    (*ppu).window_line = (*ppu).window_line.wrapping_add(1);
                }
                if !(*ctx).ppu_trace_file.is_null() && (*ppu).ly as i32 == 0 {
                    gbrt_log_oam_snapshot(
                        ctx,
                        b"scanline-0\0" as *const u8 as *const ::core::ffi::c_char,
                    );
                }
                if !(*ctx).ppu_trace_file.is_null() {
                    gbrt_log_ppu_scanline(
                        ctx,
                        (*ppu).ly,
                        (*ppu).mode as u8,
                        (*ppu).lcdc,
                        (*ppu).stat,
                        (*ppu).scx,
                        (*ppu).scy,
                        (*ppu).wx,
                        (*ppu).wy,
                        (*ppu).bgp,
                        (*ppu).obp0,
                        (*ppu).obp1,
                        (*ppu).window_line,
                        (*ppu).window_triggered,
                    );
                }
                if cycles >= (*ppu).hblank_length as u32
                    && (*ppu).hblank_length as i32 > 1
                    && (*ctx).config.model == GB_MODEL_DMG
                    && (*ctx).ppu_trace_file.is_null()
                    && (*ppu).lcd_startup_phase == 0
                    && ((*ppu).scanline as i32) < 143
                    && (*ppu).stat as i32 & 0x78 == 0
                    && !(*ppu).vblank_oam_irq_source
                {
                    cycles = cycles.wrapping_sub((*ppu).hblank_length as u32);
                    (*ppu).mode_cycles = 0;
                    (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
                    (*ppu).mode = (*ppu).stat_irq_mode as PPUMode;
                    (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
                    (*ppu).stat_irq_state = false;
                    (*ppu).scanline = (*ppu).scanline.wrapping_add(1);
                    (*ppu).ly = (*ppu).scanline;
                    update_stat_deferring_lyc_rise(ppu, ctx);
                } else {
                    (*ppu).mode = PPU_MODE_HBLANK;
                    let sprite_line: bool = (*ppu).visible_sprite_count as u32 > 0;
                    if sprite_line {
                        (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
                    }
                    (*ppu).stat_irq_mode = PPU_MODE_HBLANK as u8;
                    (*ppu).mode_cycles = 0;
                    update_stat(ppu, ctx);
                    check_stat_interrupt(
                        ppu,
                        ctx,
                        b"draw->hblank\0" as *const u8 as *const ::core::ffi::c_char,
                    );
                    gbrt_hdma_hblank(ctx);
                }
            }
            _ => {}
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn ppu_cycles_until_next_event(
    ppu: *const GBPPU,
    ctx: *const GBContext,
) -> u32 {
    if ppu.is_null() || (*ppu).lcdc as i32 & 0x80 == 0 {
        return u32::MAX;
    }
    match (*ppu).mode {
        PPU_MODE_OAM => {
            if (*ppu).visible_mode as i32 == PPU_MODE_HBLANK as i32 && (*ppu).mode_cycles < 4 {
                let target: u32 = if (*ppu).stat_irq_mode as i32 != PPU_MODE_OAM as i32 {
                    3
                } else {
                    4
                };
                return target.wrapping_sub((*ppu).mode_cycles);
            }
            return if (*ppu).mode_cycles < 80 {
                80u32.wrapping_sub((*ppu).mode_cycles)
            } else {
                0
            };
        }
        PPU_MODE_DRAW => return 1,
        PPU_MODE_HBLANK => {
            if (*ppu).visible_mode as i32 == PPU_MODE_DRAW as i32 && (*ppu).mode_cycles < 1 {
                return 1u32.wrapping_sub((*ppu).mode_cycles);
            }
            if (*ppu).lcd_startup_phase as i32 == LCD_STARTUP_MODE0 as i32 {
                return if (*ppu).mode_cycles < 83 {
                    83u32.wrapping_sub((*ppu).mode_cycles)
                } else {
                    0
                };
            }
            let entering_vblank: bool = ((*ppu).scanline as u32).wrapping_add(1) == 144;
            let early_oam_edge: bool = (*ppu).lcd_startup_phase as i32 == LCD_STARTUP_NONE as i32
                && !entering_vblank
                && (*ppu).hblank_length as u32 > 0
                && (*ppu).mode_cycles < ((*ppu).hblank_length as u32).wrapping_sub(1);
            let cgb_vblank_oam_edge: bool = entering_vblank as i32 != 0
                && ppu_is_cgb_hardware(ctx) as i32 != 0
                && (*ppu).hblank_length as u32 >= 4
                && (*ppu).mode_cycles < ((*ppu).hblank_length as u32).wrapping_sub(4);
            let mut target_0: u32 = (*ppu).hblank_length as u32;
            if early_oam_edge as i32 != 0
                && ((*ppu).hblank_length as u32).wrapping_sub(1) < target_0
            {
                target_0 = ((*ppu).hblank_length as u32).wrapping_sub(1) as u32;
            }
            if cgb_vblank_oam_edge as i32 != 0
                && ((*ppu).hblank_length as u32).wrapping_sub(4) < target_0
            {
                target_0 = ((*ppu).hblank_length as u32).wrapping_sub(4) as u32;
            }
            return if (*ppu).mode_cycles < target_0 {
                target_0.wrapping_sub((*ppu).mode_cycles)
            } else {
                0
            };
        }
        PPU_MODE_VBLANK => {
            let mut target_1: u32 = 456;
            if (*ppu).scanline as u32 == 153 && (*ppu).mode_cycles < 4 {
                target_1 = 4;
            }
            return if (*ppu).mode_cycles < target_1 {
                target_1.wrapping_sub((*ppu).mode_cycles)
            } else {
                0
            };
        }
        _ => return 0,
    };
}
#[no_mangle]
pub unsafe extern "C" fn ppu_read_register(ppu: *mut GBPPU, addr: u16) -> u8 {
    match addr {
        0xff40 => (*ppu).lcdc,
        0xff41 => (*ppu).stat | 0x80,
        0xff42 => (*ppu).scy,
        0xff43 => (*ppu).scx,
        0xff44 => (*ppu).ly,
        0xff45 => (*ppu).lyc,
        0xff46 => (*ppu).dma,
        0xff47 => (*ppu).bgp,
        0xff48 => (*ppu).obp0,
        0xff49 => (*ppu).obp1,
        0xff4a => (*ppu).wy,
        0xff4b => (*ppu).wx,
        0xff68 => (*ppu).bgpi | 0x40,
        0xff69 if (*ppu).visible_mode != PPU_MODE_DRAW as u8 => {
            (*ppu).bg_palette_ram[usize::from((*ppu).bgpi & 63)]
        }
        0xff6a => (*ppu).obpi | 0x40,
        0xff6b if (*ppu).visible_mode != PPU_MODE_DRAW as u8 => {
            (*ppu).obj_palette_ram[usize::from((*ppu).obpi & 63)]
        }
        _ => 0xff,
    }
}
#[no_mangle]
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
pub unsafe extern "C" fn ppu_write_register(
    ppu: *mut GBPPU,
    ctx: *mut GBContext,
    addr: u16,
    value: u8,
) {
    static mut ppu_write_count: i32 = 0;
    ppu_write_count += 1;
    let old_value = ppu_read_register(ppu, addr);
    match i32::from(addr) {
        0xff40 => {
            let old_lcdc = (*ppu).lcdc;
            (*ppu).lcdc = value;
            if old_lcdc as i32 & 0x80 != 0 && value as i32 & 0x80 == 0 {
    #[cfg(raster)]
    raster::finish();
                (*ppu).ly = 0;
                (*ppu).scanline = 0;
                (*ppu).window_line = 0;
                (*ppu).window_triggered = false;
                (*ppu).window_y_triggered = false;
                (*ppu).window_active_line = false;
                (*ppu).window_rendered_line = false;
                (*ppu).mode = PPU_MODE_HBLANK;
                (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
                (*ppu).stat_irq_mode = PPU_MODE_HBLANK as u8;
                (*ppu).lcd_startup_phase = LCD_STARTUP_NONE as u8;
                (*ppu).mode_cycles = 0;
                (*ppu).mode3_length = 172;
                (*ppu).hblank_length = 204;
                (*ppu).frame_ready = false;
                (*ppu).stat &= !3;
                *(*ctx).io.add(0x41) = (*ppu).stat;
                *(*ctx).io.add(0x44) = 0;
                gbrt_note_lcd_transition(ctx, false, old_lcdc, value, (*ppu).ly, (*ppu).mode as u8);
            } else if old_lcdc as i32 & 0x80 == 0 && value as i32 & 0x80 != 0 {
                (*ppu).ly = 0;
                (*ppu).scanline = 0;
                (*ppu).window_line = 0;
                (*ppu).window_triggered = false;
                (*ppu).window_y_triggered = false;
                (*ppu).window_active_line = false;
                (*ppu).window_rendered_line = false;
                (*ppu).mode = PPU_MODE_HBLANK;
                (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
                (*ppu).stat_irq_mode = PPU_MODE_HBLANK as u8;
                (*ppu).lcd_startup_phase = LCD_STARTUP_MODE0 as u8;
                (*ppu).mode_cycles = 0;
                (*ppu).mode3_length = 172;
                (*ppu).hblank_length = 204;
                (*ppu).frame_ready = false;
                update_stat(ppu, ctx);
                check_stat_interrupt(
                    ppu,
                    ctx,
                    b"lcd-enable-lyc\0" as *const u8 as *const ::core::ffi::c_char,
                );
                gbrt_note_lcd_transition(ctx, true, old_lcdc, value, (*ppu).ly, (*ppu).mode as u8);
            }
        }
        0xff41 => {
            (*ppu).stat = ((*ppu).stat & 7) | (value & 0x78);
            if (*ppu).lcdc as i32 & 0x80 != 0 {
                update_stat(ppu, ctx);
                check_stat_interrupt(
                    ppu,
                    ctx,
                    b"stat-write\0" as *const u8 as *const ::core::ffi::c_char,
                );
            }
        }
        0xff42 => {
            (*ppu).scy = value;
        }
        0xff43 => {
            (*ppu).scx = value;
            if (*ppu).mode == PPU_MODE_DRAW && !ppu_is_cgb_hardware(ctx) {
                if (*ppu).mode_cycles <= 4 {
                    (*ppu).draw_startup = 12 + (value & 7) - (*ppu).mode_cycles as u8;
                    (*ppu).latched_scx = value;
                }
            }
        }
        0xff45 => {
            (*ppu).lyc = value;
            if (*ppu).lcdc as i32 & 0x80 != 0 {
                update_stat(ppu, ctx);
                check_stat_interrupt(
                    ppu,
                    ctx,
                    b"lyc-write\0" as *const u8 as *const ::core::ffi::c_char,
                );
            }
        }
        0xff46 => {
            (*ppu).dma = value;
        }
        0xff47 => {
            (*ppu).bgp = value;
        }
        0xff48 => {
            (*ppu).obp0 = value;
        }
        0xff49 => {
            (*ppu).obp1 = value;
        }
        0xff4a => {
            (*ppu).wy = value;
        }
        0xff4b => {
            (*ppu).wx = value;
        }
        0xff68 => {
            (*ppu).bgpi = (value as i32 & 0xbf) as u8;
        }
        0xff69 => {
            let index: u8 = ((*ppu).bgpi as i32 & 0x3f) as u8;
            if (*ppu).mode as u32 != PPU_MODE_DRAW as u32 {
                (*ppu).bg_palette_ram[index as usize] = value;
            }
            if (*ppu).bgpi as i32 & 0x80 != 0 {
                (*ppu).bgpi = ((*ppu).bgpi as i32 & 0x80 | index as i32 + 1 & 0x3f) as u8;
            }
        }
        0xff6a => {
            (*ppu).obpi = (value as i32 & 0xbf) as u8;
        }
        0xff6b => {
            let index_0: u8 = ((*ppu).obpi as i32 & 0x3f) as u8;
            if (*ppu).mode as u32 != PPU_MODE_DRAW as u32 {
                (*ppu).obj_palette_ram[index_0 as usize] = value;
            }
            if (*ppu).obpi as i32 & 0x80 != 0 {
                (*ppu).obpi = ((*ppu).obpi as i32 & 0x80 | index_0 as i32 + 1 & 0x3f) as u8;
            }
        }
        _ => {}
    }
    if !ctx.is_null() {
        if addr as i32 >= 0xff40 && addr as i32 <= 0xff4b {
            *(*ctx).io.offset((addr as i32 - 0xff00) as isize) = ppu_read_register(ppu, addr);
        } else if addr as i32 == 0xff68 || addr as i32 == 0xff6a {
            *(*ctx).io.offset((addr as i32 - 0xff00) as isize) = ppu_read_register(ppu, addr);
        } else if addr as i32 == 0xff69 {
            *(*ctx).io.add(0x68) = ppu_read_register(ppu, 0xff68);
        } else if addr as i32 == 0xff6b {
            *(*ctx).io.add(0x6a) = ppu_read_register(ppu, 0xff6a);
        }
    }
    gbrt_log_ppu_register_write(
        ctx,
        addr,
        old_value,
        ppu_read_register(ppu, addr),
        (*ppu).ly,
        (*ppu).mode as u8,
    );
}
#[no_mangle]
pub unsafe extern "C" fn ppu_frame_ready(ppu: *mut GBPPU) -> bool {
    return (*ppu).frame_ready;
}
#[no_mangle]
pub unsafe extern "C" fn ppu_clear_frame_ready(ppu: *mut GBPPU) {
    (*ppu).frame_ready = false;
}
#[no_mangle]
pub unsafe extern "C" fn ppu_get_framebuffer(ppu: *mut GBPPU) -> *const u32 {
    return ::core::ptr::null::<u32>();
}
#[no_mangle]
pub unsafe extern "C" fn ppu_get_dmg_shade_rgb(shade: u8) -> u32 {
    return rgb555_to_rgba(dmg_palette_rgb555[(shade as u32 & 3) as usize]);
}

/// Called only at dot zero of mode 2, DMG, no enabled STAT source,
/// tracing or startup, with OAM indexed and a tracked video context.
/// No CPU bus access occurs inside this span. Leave at least one whole
/// line to publish transfer state and never cross WY or enter VBlank.
#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn window_lines(p: *mut GBPPU, c: *mut GBContext, cycles: u32) -> u32 {
    let start = (*p).scanline as usize;
    let stop = (start + (cycles / 456) as usize - 1).min(142);
    let mut y = start;
    let mut win = (*p).window_line;
    while y < stop && y != (*p).wy as usize {
        let line = (&raw mut saved_lines).cast::<LineResult>().add(y);
        let k = &raw const (*line).key;
        if line_objects.count[y] == 0
            && clean[y >> 5] & (1 << (y & 31)) != 0
            && (*line).dots != 0
            && (*line).window
            && (*k).count == 0
            && (*k).lcdc == (*p).lcdc
            && (*k).scx == (*p).scx
            && (*k).wx == (*p).wx
            && (*k).wy_trigger != 0
            && (*k).bgp == (*p).bgp
            && line_scy[y] == (*p).scy
            && line_win[y] == win
        {
            (*line).partial = false;
        } else {
            (*p).ly = y as u8;
            (*p).scanline = y as u8;
            (*p).window_line = win;
            ppu_begin_dot_transfer(p, c);
            (*line).partial = false;
            complete_row(p, c, line);
            (*p).mode_cycles = 0;
        }
        win = win.wrapping_add(1);
        y += 1;
    }
    if y != start {
        (*p).window_triggered = true;
        (*p).window_line = win;
        (*p).ly = y as u8;
        (*p).scanline = y as u8;
    }
    (y - start) as u32 * 456
}

/// Compare live sprite bytes directly. No speculative VRAM caching. The OAM
/// selection and its ordering have already been latched for this line.
#[inline(always)]
unsafe fn same_objects(p: *const GBPPU, c: *const GBContext, k: *const LineKey) -> bool {
    let count = (*p).visible_sprite_count as usize;
    if (*k).count as usize != count {
        return false;
    }
    if count == 0 {
        return true;
    }
    if (*p).obp0 != (*k).obp0 || (*p).obp1 != (*k).obp1 {
        return false;
    }
    for i in 0..count {
        let o = (*c).oam.add(4 * (*p).visible_sprite_indices[i] as usize);
        let flags = *o.add(3);
        let sprite = (*k).obj[i];
        if sprite[0] != (*p).visible_sprite_x[i] || sprite[1] != flags {
            return false;
        }
        let mut tile = *o.add(2) as usize;
        let height = (*p).line_sprite_height as usize;
        if height == 16 {
            tile &= !1;
        }
        let mut row = (*p).ly as usize + 16 - (*p).visible_sprite_y[i] as usize;
        if flags & 64 != 0 {
            row = height - 1 - row;
        }
        let data = (*c).vram.add(16 * tile + 2 * row);
        if sprite[2] != *data || sprite[3] != *data.add(1) {
            return false;
        }
    }
    true
}

// SCX fine displacement is latched during startup. Later writes can still change tile selection.
#[inline]
fn draw_scroll(p: &GBPPU) -> u8 {
    (p.scx & !7) | (p.latched_scx & 7)
}

#[cfg(test)]
pub(crate) mod tile_tests {
    // Cargo can run the standalone replay and the tile tests concurrently.
    pub(crate) static VIDEO: std::sync::Mutex<()> = std::sync::Mutex::new(());
    #[test]
    fn strip_keys_follow_changed_and_scrolled_pixels() {
        let _lock = VIDEO.lock().unwrap();
        let mut strip: Strip = unsafe { core::mem::zeroed() };
        let mut pixels = [0u8; 160];
        let mut words: [u16; 21] = core::array::from_fn(|i| (2417 * i) as u16);
        unsafe {
            let saved = strip_mem[0];
            strip_mem[0] = (&raw mut strip).cast();
            for step in 0..96 {
                let bgp = if step < 48 { 0xe4 } else { 0x1b };
                match step % 24 {
                    0..=7 => words.rotate_left(1),
                    8..=15 => words.rotate_right(1),
                    16 => words[0] ^= 255,
                    17 => words[20] ^= 0xff00,
                    18 => words[10] ^= 0x55aa,
                    19 => words.reverse(),
                    _ => (),
                }
                let surface = Surface { pixels: pixels.as_mut_ptr(), ly: 0, scy: 0, bgp };
                let skip = step % 8;
                blit_tiles(surface, words.as_ptr(), 0, skip as u32, 160, 0, 160);
                assert_eq!(strip.words[..21], words);
                for (i, &shade) in pixels.iter().enumerate() {
                    let x = i + skip;
                    let [lo, hi] = words[x / 8].to_le_bytes();
                    let raw = tile_pixel(lo, hi, 7 - (x % 8) as u8);
                    assert_eq!(shade, apply_palette(raw, bgp));
                }
            }
            strip_mem[0] = saved;
        }
    }


    #[test]
    fn fragments_preserve_neighbors_at_all_alignments() {
        let tile = DmgTileRow { key: 0, shades: [0, 3, 1, 2, 3, 2, 1, 0] };
        for first in 0..8 {
            for n in 1..=8-first {
                for start in 4..8 {
                    let mut out = [255u8; 20];
                    let mut expected = out;
                    expected[start..start+n].copy_from_slice(&tile.shades[first..first+n]);
                    unsafe {
                        copy_tile_fragment(out.as_mut_ptr().add(start), tile.shades.as_ptr().add(first), n as u32);
                    }
                    assert_eq!(out, expected);
                }
            }
        }
    }

    use super::*;
    // This module is also built in isolation by tests/window.rs. The
    // runtime test supplies the actual bus, DMA and corruption handlers.
    pub(crate) fn check_sprite_index(
        write: unsafe extern "C" fn(*mut GBContext, u16, u8),
        advance: unsafe extern "C" fn(*mut GBContext, u32),
        glitches: [unsafe extern "C" fn(*mut GBContext, u16); 2],
    ) {
        let _guard = VIDEO.lock().unwrap();
        unsafe {
            let mut oam = [0u8; 160];
            let mut ctx: GBContext = core::mem::zeroed();
            let mut ppu: GBPPU = core::mem::zeroed();
            ctx.oam = oam.as_mut_ptr();
            ctx.ppu = (&raw mut ppu).cast();
            let c = &raw mut ctx;
            tracked_video = c;
            invalidate_objects();
            index_objects(&ppu, c);
            assert!(indexed_owner == c);
            write(c, 0xfe00, 16);
            assert!(indexed_owner.is_null());
            index_objects(&ppu, c);
            assert!(line_objects.count[0] == 1 && line_objects.count[8] == 0);
            ppu.lcdc = 4;
            index_objects(&ppu, c);
            assert!(line_objects.count[8] == 1);

            // Force the contiguous and the bytewise DMA path in turn.
            let mut wram = [0u8; 8192];
            ctx.wram = wram.as_mut_ptr();
            for (bank, y) in [(1, 0), (2, 16)] {
                ctx.wram.write(y);
                ctx.wram_bank = bank;
                ctx.dma.active = 1;
                ctx.dma.active_source_high = 0xc0;
                ctx.dma.progress = 0;
                ctx.dma.cycles_remaining = 644;
                advance(c, 4);
                assert!(indexed_owner.is_null());
                index_objects(&ppu, c);
                assert!(line_objects.count[0] == y / 16);
            }
            ctx.dma.active = 0;
            ppu.lcdc |= 0x80;
            ppu.mode = PPU_MODE_OAM;
            for access in glitches {
                access(c, 0xfe08);
                assert!(indexed_owner.is_null());
                index_objects(&ppu, c);
            }
            tracked_video = core::ptr::null();
            invalidate_objects();
            index_objects(&ppu, c);
            ctx.oam.write_bytes(0, 160);
            index_objects(&ppu, c);
            assert!(line_objects.count[0] == 0);
            invalidate_objects();
        }
    }



    #[test]
    fn viewport_matches_every_scroll_and_alignment() {
        let mut strip = [0u32; 46];
        unsafe {
            let src = strip.as_mut_ptr().cast::<u8>();
            for i in 0..184 {
                src.add(i).write((i * 151 + i / 7) as u8);
            }
            for offset in 0..24 {
                for alignment in 0..4 {
                    let mut output = [0xa5a5a5a5u32; 42];
                    let dst = output.as_mut_ptr().cast::<u8>();
                    copy_view(dst.add(4 + alignment), src, offset);
                    for i in 0usize..168 {
                        let x = i.wrapping_sub(4 + alignment);
                        let expected = if x < 160 { src.add(offset + x).read() } else { 0xa5 };
                        assert_eq!(dst.add(i).read(), expected);
                    }
                }
            }
        }
    }

    #[test]
    fn scroll_preserves_overlapping_rows_and_edges() {
        for right in [false, true] {
            let mut strip: Strip = unsafe { core::mem::zeroed() };
            strip.words = core::array::from_fn(|i| (257 * i) as u16);
            strip.shades = core::array::from_fn(|i| i as u8);
            let mut expected = strip;
            if right {
                expected.words.copy_within(0..20, 1);
                expected.shades.copy_within(0..160, 24);
            } else {
                expected.words.copy_within(1..21, 0);
                expected.shades.copy_within(24..184, 0);
            }
            slide_tiles(&mut strip.words, right);
            slide_pixels(&mut strip, right);
            assert_eq!(strip.words, expected.words);
            assert_eq!(strip.shades, expected.shades);
            for offset in 0..=1 {
                let a = &strip.words[offset..];
                let mut b = [0u16; 21];
                b[1-offset..21-offset].copy_from_slice(&a[..20]);
                let b = &mut b[1-offset..];
                unsafe {
                    assert!(shifted_match(a.as_ptr(), b.as_ptr()));
                    for j in 0..20 {
                        b[j] ^= 0x8000;
                        assert!(!shifted_match(a.as_ptr(), b.as_ptr()));
                        b[j] ^= 0x8000;
                    }
                }
            }
        }
    }

    #[test]
    fn strip_equality_checks_alignment_and_last_pixel_pair() {
        let a = [0u32; 11];
        let mut b = a;
        unsafe {
            let src = a.as_ptr().cast::<u16>();
            for delta in [0, 1] {
                let dst = b.as_mut_ptr().cast::<u16>().add(delta);
                for size in 1..=21 {
                    assert!(same_strip(src, dst, size));
                    for i in 0..size {
                        dst.add(i).write(0xa55a);
                        assert!(!same_strip(src, dst, size));
                        dst.add(i).write(0);
                    }
                }
            }
        }
    }

    #[test]
    fn aligned_rows_match_unaligned_byte_path() {
        let _guard = VIDEO.lock().unwrap();
        // Use identical VRAM
        // bytes at opposite alignments, including signed tiles and map wrap.
        let mut storage = [0u16; 8193];
        let base = storage.as_mut_ptr().cast::<u8>();
        unsafe {
            for offset in [0, 8193] {
                for i in 0..8192 {
                    base.add(offset + i).write((i * 137 + i / 17) as u8);
                }
            }
            band_owner = base;
            tile_band.vram = core::ptr::null();
            for lcdc in [0, 16] {
                for x in [0, 91, 248, 255] {
                    for y in 0..256 {
                        let mut a = [0u16; 21];
                        let mut b = a;
                        source_words(a.as_mut_ptr(), base, lcdc, 0x9800, x, y, 160, y % 144);
                        source_words(b.as_mut_ptr(), base.add(8193), lcdc, 0x9800, x, y, 160, y % 144);
                        assert_eq!(a, b);
                    }
                }
            }
            band_owner = core::ptr::null();
            tile_band.vram = core::ptr::null();
        }
    }
}
