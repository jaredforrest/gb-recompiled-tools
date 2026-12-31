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

#[cfg(test)]
impl Strip {
    fn blank() -> Self {
        Self { tag: 0, words: [0; 22], shades: [0; 184], start: 0 }
    }
}
