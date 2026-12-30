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
    #[cfg(all(raster, parallel_rows))]
    raster::invalidate_pages(8192);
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
    #[cfg(all(raster, parallel_rows))]
    raster::invalidate_pages(off);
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
    #[cfg(all(raster, parallel_rows))]
    raster::invalidate_pages(8192);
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
