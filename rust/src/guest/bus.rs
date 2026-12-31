// The CPU owns the raw memory map. Keep each pointer access local because
// callbacks, DMA and bank changes can invalidate a cached mapping.
// Word operations are two ordered byte accesses, including at 0xffff.
// Keep address tests wide in both handlers. The Xtensa backend emits
// extra masking for narrow arithmetic in this hot path.
macro_rules! reserved_vram {
    ($ctx:ident, $addr:ident) => {
        u32::from($addr).wrapping_sub(0x8000) < 8192
            && s3_cpu.owner == $ctx
            && (*$ctx).safe_ticks != 0
            && s3_cpu.vram_safe as i32 != 0
            && (*$ctx).vram_bank == 0
    };
}
macro_rules! sync_bus {
    ($ctx:ident, $addr:ident, $address:expr, $write:expr) => {{
        if s3_cpu.owner == $ctx
            && (u32::from($addr).wrapping_sub(0x8000) < 0x4000
                || $address >= 0xfe00 && ($address < 0xff80 || $address == 0xffff))
        {
            if $address >= 0xa000 || (*$ctx).safe_ticks == 0 || !s3_cpu.vram_safe {
                commit_at!($ctx, app::barriers::bus($addr, $write));
            }
        }
    }};
}
#[inline]
unsafe extern "C" fn reserved_rom(ctx: *mut GBContext, addr: u16) -> u8 {
    let b = (i32::from((*ctx).rom_bank_low) & 127) as u32;
    let bank: u32 = if (addr as i32) < 0x4000 {
        0
    } else if b != 0 {
        b & 63
    } else {
        1
    };
    *(*ctx)
        .rom
        .add((bank << 14 | (i32::from(addr) & 0x3fff) as u32) as usize)
}
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn gbrt_read8_impl(ctx: *mut GBContext, addr: u16, trigger_oam_bug: bool) -> u8 {
    let address = i32::from(addr);
    if reserved_vram!(ctx, addr) {
        return *(*ctx).vram.offset((address - 0x8000) as isize);
    }
    if address < 0x8000 && s3_cpu.owner == ctx && (*ctx).dma.active == 0 && (*ctx).dma.pending == 0
    {
        return reserved_rom(ctx, addr);
    }
    // JOYP is sampled from the input latch. Device ticks inside a
    // reservation cannot change the pins or start a DMA transfer.
    if addr == 0xff00 && reserved_io(ctx) {
        return bus_read_joypad(ctx);
    }
    #[cfg(all(blank_bus, not(ppu_window)))]
    if addr == 0xff44 && inside_blank(ctx) {
        return (*(*ctx).ppu.cast::<GBPPU>()).ly;
    }
    #[cfg(div_stamp)]
    if let Some(value) = reserved_div(ctx, addr) { return value; }
    sync_bus!(ctx, addr, address, false);
    if gb_oam_dma_blocks_cpu_addr(ctx, addr) {
        return bus_read_blocked(ctx, addr);
    }
    bus_read_mapped(ctx, addr, trigger_oam_bug)
}
#[inline(always)]
unsafe extern "C" fn hot_ram(ctx: *mut GBContext, addr: u16) -> *mut u8 {
    if u32::from(addr).wrapping_sub(0xff80) < 127 {
        return (*ctx).hram.offset((i32::from(addr) - 0xff80) as isize);
    }
    if u32::from(addr).wrapping_sub(0xa000) < 8192
        && s3_cpu.owner == ctx
        && (*ctx).safe_ticks != 0
        && (*ctx).ram_enabled != 0
        && (*ctx).rtc_mode == 0
        && !(*ctx).eram.is_null()
        && (*ctx).eram_size != 0
        && (*ctx).mbc_type as i32 == 0x13
        && (*ctx).dma.pending == 0
        && (*ctx).dma.active == 0
    {
        repeat_stage = 0;
        return (*ctx).eram.offset(gb_eram_index(ctx, addr) as isize);
    }
    if u32::from(addr).wrapping_sub(0xc000) < 8192
        && (*ctx).dma.pending == 0
        && (*ctx).dma.active == 0
    {
        return (*ctx).wram.offset((addr as i32 & 4095) as isize).offset(
            (if addr as i32 & 4096 != 0 {
                (*ctx).wram_bank as i32 * 0x1000
            } else {
                0
            }) as isize,
        );
    }
    core::ptr::null_mut()
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_read8(ctx: *mut GBContext, addr: u16) -> u8 {
    let ram = hot_ram(ctx, addr);
    if !ram.is_null() {
        return *ram;
    }
    gbrt_read8_impl(ctx, addr, true)
}
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn gbrt_write8_impl(
    ctx: *mut GBContext,
    addr: u16,
    value: u8,
    trigger_oam_bug: bool,
) {
    if reserved_vram!(ctx, addr) {
        if *(*ctx).vram.offset((i32::from(addr) - 0x8000) as isize) as i32 != value as i32 {
            video_changed(ctx, (addr as i32 - 0x8000) as u32);
            *(*ctx).vram.offset((i32::from(addr) - 0x8000) as isize) = value;
        }
        return;
    }
    if addr == 0xff00 && reserved_io(ctx) {
        *(*ctx).io = value;
        return;
    }
    // Identical NR32 writes leave the pending interval at one level.
    #[cfg(any(not(audio_worker), all(audio_stream, audio_latch)))]
    if addr == 0xff1c && reserved_io(ctx) && capture_audio(ctx) != 0 {
        if same_wave_level(ctx, value) {
            return;
        }
    }
    #[cfg(all(blank_bus, not(ppu_window)))]
    if matches!(addr, 0xff42 | 0xff43) && inside_blank(ctx) {
        ppu_write_register((*ctx).ppu.cast(), ctx, addr, value);
        return;
    }
    #[cfg(video_events)]
    if matches!(addr, 0xff42 | 0xff43 | 0xff47..=0xff4b) && reserved_io(ctx)
        && video_events::write(ctx, addr, value) { return; }
    #[cfg(audio_prefix)]
    if reserved_audio(ctx, addr, value) { return; }
    sync_bus!(ctx, addr, i32::from(addr), true);
    if gb_oam_dma_blocks_cpu_addr(ctx, addr) {
        return;
    }
    bus_write_mapped(ctx, addr, value, trigger_oam_bug)
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_write8(ctx: *mut GBContext, addr: u16, value: u8) {
    let ram = hot_ram(ctx, addr);
    if !ram.is_null() {
        *ram = value;
        return;
    }
    gbrt_write8_impl(ctx, addr, value, true);
}
#[no_mangle]
pub unsafe extern "C" fn gb_read16(ctx: *mut GBContext, addr: u16) -> u16 {
    u16::from_le_bytes([gb_read8(ctx, addr), gb_read8(ctx, addr.wrapping_add(1))])
}
#[no_mangle]
pub unsafe extern "C" fn gb_write16(ctx: *mut GBContext, addr: u16, value: u16) {
    let [lo, hi] = value.to_le_bytes();
    gb_write8(ctx, addr, lo);
    gb_write8(ctx, addr.wrapping_add(1), hi);
}

include!("bus_read.rs");
include!("bus_read_io.rs");
include!("bus_write.rs");
include!("bus_write_io.rs");
include!("bus_lcd.rs");

#[inline(always)]
unsafe fn reserved_io(ctx: *mut GBContext) -> bool {
    s3_cpu.owner == ctx
        && (*ctx).safe_ticks != 0
        && (*ctx).dma.pending == 0
        && (*ctx).dma.active == 0
}

#[cfg(any(not(audio_worker), all(audio_stream, audio_latch)))]
#[inline(always)]
unsafe fn same_wave_level(ctx: *mut GBContext, value: u8) -> bool {
    // Only consult the live level when the CPU owns the APU. An
    // outstanding handoff must go through the ordered bus path.
    #[cfg(all(audio_stream, audio_worker))]
    let owned = !super::audio_job::pending();
    #[cfg(not(audio_worker))]
    let owned = true;
    let apu = (*ctx).apu.cast::<super::audio::GBAudio>();
    owned && !apu.is_null() && (*apu).nr52 & 0x80 != 0 && (*apu).ch3.nr32 == value
}
