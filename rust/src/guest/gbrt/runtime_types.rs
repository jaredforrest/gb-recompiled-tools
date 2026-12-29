#[derive(Copy, Clone)]
#[repr(C)]
pub struct CpuWindow {
    pub owner: *mut GBContext,
    pub dispatch: *mut GBContext,
    pub span: u32,
    pub vram_safe: bool,
}
pub type GBDMABus = u32;
pub const GB_DMA_BUS_WRAM: GBDMABus = 3;
pub const GB_DMA_BUS_VRAM: GBDMABus = 2;
pub const GB_DMA_BUS_CARTRIDGE: GBDMABus = 1;
pub const GB_DMA_BUS_NONE: GBDMABus = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct TraceSnapshot {
    pub pc: u16,
    pub bank: u16,
    pub raw: u16,
    pub regs: [u16; 10],
    pub remaining: u32,
    pub high: [u8; 127],
    pub padding: u8,
    pub low: [u8; 8192],
}
