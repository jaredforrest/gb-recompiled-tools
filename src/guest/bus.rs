// The CPU owns the raw memory map. Keep each pointer access local because
// callbacks, DMA and bank changes can invalidate a cached mapping.
// Word operations are two ordered byte accesses, including at 0xffff.

// Keep address tests wide in both handlers. The Xtensa backend emits
// extra masking for narrow arithmetic in this hot path.
macro_rules! sync_bus {
    ($ctx:ident, $addr:ident, $address:expr) => {{
        if s3_cpu.owner == $ctx
            && (u32::from($addr).wrapping_sub(0x8000) < 0x4000
                || $address >= 0xfe00 && ($address < 0xff80 || $address == 0xffff))
        {
            if $address >= 0xa000 || (*$ctx).safe_ticks == 0 || !s3_cpu.vram_safe {
                s3_commit($ctx);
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
    if u32::from(addr).wrapping_sub(0x8000) < 8192
        && s3_cpu.owner == ctx
        && (*ctx).safe_ticks != 0
        && s3_cpu.vram_safe as i32 != 0
        && (*ctx).vram_bank == 0
    {
        return *(*ctx).vram.offset((address - 0x8000) as isize);
    }
    if address < 0x8000 && s3_cpu.owner == ctx && (*ctx).dma.active == 0 && (*ctx).dma.pending == 0
    {
        return reserved_rom(ctx, addr);
    }
    sync_bus!(ctx, addr, address);
    if gb_oam_dma_blocks_cpu_addr(ctx, addr) {
        if !gb_is_cgb_hardware(ctx)
            && (*ctx).dma.active != 0
            && (*ctx).dma.progress as i32 > 0
            && address < 0xfe00
        {
            let source_addr: u16 = (((*ctx).dma.active_source_high as u16 as i32) << 8
                | ((*ctx).dma.progress as u32).wrapping_sub(1) as u16 as i32)
                as u16;
            return gb_direct_read_oam_dma_source(ctx, source_addr);
        }
        return 0xff;
    }
    if address < 0x8000 {
        let mut rom_offset: size_t = 0;
        return (if gb_resolve_rom_offset(ctx, addr, &raw mut rom_offset) as i32 != 0 {
            gbrt_data_mod_read_rom(ctx, rom_offset, false) as i32
        } else {
            0xff
        }) as u8;
    }
    if address < 0xa000 {
        gb_sync(ctx);
        if gb_ppu_blocks_cpu_vram_read(ctx) {
            return 0xff;
        }
        return *(*ctx)
            .vram
            .offset(((*ctx).vram_bank as i32 * 0x2000 + (address - 0x8000)) as isize);
    }
    if address < 0xc000 {
        if (*ctx).ram_enabled == 0 {
            return 0xff;
        }
        if (*ctx).rtc_mode != 0 {
            match (*ctx).rtc_reg as i32 {
                8 => return (*ctx).rtc.latched_s,
                9 => return (*ctx).rtc.latched_m,
                10 => return (*ctx).rtc.latched_h,
                11 => return (*ctx).rtc.latched_dl,
                12 => return (*ctx).rtc.latched_dh,
                _ => return 0xff,
            }
        }
        if (*ctx).mbc_type as i32 >= 0x5 && (*ctx).mbc_type as i32 <= 0x6 {
            if !(*ctx).eram.is_null() {
                return (*(*ctx).eram.offset((address - 0xa000 & 0x1ff) as isize) as i32 | 0xf0)
                    as u8;
            }
            return 0xff;
        }
        if !(*ctx).eram.is_null() && (*ctx).eram_size != 0 {
            return *(*ctx).eram.offset(gb_eram_index(ctx, addr) as isize);
        }
        return 0xff;
    }
    if address < 0xd000 {
        return *(*ctx).wram.offset((address - 0xc000) as isize);
    }
    if address < 0xe000 {
        return *(*ctx)
            .wram
            .offset(((*ctx).wram_bank as i32 * 0x1000 + (address - 0xd000)) as isize);
    }
    if address < 0xfe00 {
        return gbrt_read8_impl(ctx, (address - 0x2000) as u16, trigger_oam_bug);
    }
    if address < 0xff00 {
        gb_sync(ctx);
        if trigger_oam_bug {
            gbrt_trigger_oam_bug_read(ctx, addr);
        }
        if address >= 0xfea0 {
            return 0xff;
        }
        if gb_ppu_blocks_cpu_oam_read(ctx) {
            return 0xff;
        }
        return *(*ctx).oam.offset((address - 0xfe00) as isize);
    }
    if address < 0xff80 {
        if address == 0xff00 {
            let joypad = (*ctx).joypad.cast::<GBJoypadState>();
            let select = *(*ctx).io;
            let (dpad, buttons) = if joypad.is_null() {
                (g_joypad_dpad, g_joypad_buttons)
            } else {
                ((*joypad).dpad, (*joypad).buttons)
            };
            let mut result = 0xcf | (select & 0x30);
            if select & 0x10 == 0 {
                result &= dpad;
            }
            if select & 0x20 == 0 {
                result &= buttons;
            }
            return result;
        }
        if address == 0xff04 {
            return ((*ctx).div_counter as i32 >> 8) as u8;
        }
        if address == 0xff0f {
            return (0xe0 | *(*ctx).io.add(0xf) as i32 & 0x1f) as u8;
        }
        if address == 0xff4d {
            if !gb_is_cgb_mode(ctx) {
                return 0xff;
            }
            return (*(*ctx).io.add(0x4d) as i32 & 0x1
                | (if (*ctx).cgb_double_speed != 0 {
                    0xfe
                } else {
                    0x7e
                })) as u8;
        }
        if address == 0xff4f {
            if !gb_is_cgb_mode(ctx) {
                return 0xff;
            }
            return ((*ctx).vram_bank as i32 | 0xfe) as u8;
        }
        if address >= 0xff51 && address <= 0xff54 {
            if !gb_is_cgb_mode(ctx) {
                return 0xff;
            }
            return *(*ctx).io.offset((address - 0xff00) as isize);
        }
        if address == 0xff55 {
            return gb_hdma_status_read(ctx);
        }
        if address == 0xff56 {
            if !gb_is_cgb_mode(ctx) {
                return 0xff;
            }
            return 0x3e;
        }
        if address == 0xff6c {
            if !gb_is_cgb_mode(ctx) {
                return 0xff;
            }
            return (0xfe | (*((*ctx).ppu as *mut GBPPU)).opri as i32 & 0x1) as u8;
        }
        if address == 0xff72 || address == 0xff73 {
            if !gb_is_cgb_hardware(ctx) {
                return 0xff;
            }
            return *(*ctx).io.offset((address - 0xff00) as isize);
        }
        if address == 0xff74 {
            if !gb_is_cgb_mode(ctx) {
                return 0xff;
            }
            return *(*ctx).io.add(0x74);
        }
        if address == 0xff75 {
            if !gb_is_cgb_hardware(ctx) {
                return 0xff;
            }
            return (*(*ctx).io.add(0x75) as i32 | 0x8f) as u8;
        }
        if address == 0xff76 {
            if !gb_is_cgb_hardware(ctx) {
                return 0xff;
            }
            if (*ctx).apu.is_null() {
                return 0;
            }
            gbrt_audio_sync(ctx);
            return gb_audio_read_pcm12((*ctx).apu);
        }
        if address == 0xff77 {
            if !gb_is_cgb_hardware(ctx) {
                return 0xff;
            }
            if (*ctx).apu.is_null() {
                return 0;
            }
            gbrt_audio_sync(ctx);
            return gb_audio_read_pcm34((*ctx).apu);
        }
        if address == 0xff70 {
            if !gb_is_cgb_mode(ctx) {
                return 0xff;
            }
            return *(*ctx).io.add(0x70);
        }
        if address >= 0xff40 && address <= 0xff4b {
            gb_sync(ctx);
            if matches!(addr, 0xff41 | 0xff44) && !gb_is_cgb_hardware(ctx) {
                return dmg_lcd_read(&*(*ctx).ppu.cast::<GBPPU>(), addr);
            }
            return ppu_read_register((*ctx).ppu as *mut GBPPU, addr);
        }
        if address >= 0xff10 && address <= 0xff3f {
            gbrt_audio_sync(ctx);
            return gb_audio_read(ctx, addr);
        }
        // Unmapped DMG ports and unused timer bits read high.
        if address == 0xff03
            || (0xff08..=0xff0e).contains(&address)
            || (address >= 0xff4c && !gb_is_cgb_hardware(ctx))
        {
            return 0xff;
        }
        if address == 0xff07 {
            return *(*ctx).io.add(TAC) | 0xf8;
        }
        if address >= 0xff68 && address <= 0xff6b {
            gb_sync(ctx);
            return ppu_read_register((*ctx).ppu as *mut GBPPU, addr);
        }
        return *(*ctx).io.offset((address - 0xff00) as isize);
    }
    if address < 0xffff {
        return *(*ctx).hram.offset((address - 0xff80) as isize);
    }
    if address == 0xffff {
        return *(*ctx).io.add(0x80);
    }
    return 0xff;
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
    if u32::from(addr).wrapping_sub(0x8000) < 8192
        && s3_cpu.owner == ctx
        && (*ctx).safe_ticks != 0
        && s3_cpu.vram_safe as i32 != 0
        && (*ctx).vram_bank == 0
    {
        if *(*ctx).vram.offset((i32::from(addr) - 0x8000) as isize) as i32 != value as i32 {
            video_changed(ctx, (addr as i32 - 0x8000) as u32);
            *(*ctx).vram.offset((i32::from(addr) - 0x8000) as isize) = value;
        }
        return;
    }
    sync_bus!(ctx, addr, i32::from(addr));
    if gb_oam_dma_blocks_cpu_addr(ctx, addr) {
        return;
    }
    if (addr as i32) < 0x8000 && ((addr as i32) < 0x2000 || addr as i32 >= 0x4000) {
        repeat_stage = 0;
    }
    if (addr as i32) < 0x8000 {
        write_controller(ctx, addr, value);
        return;
    }
    if (addr as i32) < 0xa000 {
        gb_sync(ctx);
        if *(*ctx).io.add(0x41) as i32 & 3 == 3 {
            gbrt_log_vram_write(
                ctx,
                addr,
                value,
                0,
                b"mode-blocked\0" as *const u8 as *const ::core::ffi::c_char,
            );
            return;
        }
        if *(*ctx).vram.offset((i32::from(addr) - 0x8000) as isize) as i32 != value as i32 {
            video_changed(ctx, (addr as i32 - 0x8000) as u32);
        }
        *(*ctx)
            .vram
            .offset(((*ctx).vram_bank as i32 * 0x2000 + (addr as i32 - 0x8000)) as isize) = value;
        gbrt_log_vram_write(
            ctx,
            addr,
            value,
            1,
            b"cpu\0" as *const u8 as *const ::core::ffi::c_char,
        );
        return;
    }
    if (addr as i32) < 0xc000 {
        if (*ctx).ram_enabled == 0 {
            return;
        }
        if (*ctx).rtc_mode != 0 {
            match (*ctx).rtc_reg as i32 {
                8 => {
                    (*ctx).rtc.s = (value as i32 % 60) as u8;
                }
                9 => {
                    (*ctx).rtc.m = (value as i32 % 60) as u8;
                }
                10 => {
                    (*ctx).rtc.h = (value as i32 % 24) as u8;
                }
                11 => {
                    (*ctx).rtc.dl = value;
                }
                12 => {
                    (*ctx).rtc.dh = value;
                    (*ctx).rtc.active = value as i32 & 0x40 == 0;
                }
                _ => {}
            }
            return;
        }
        if (*ctx).mbc_type as i32 >= 0x5 && (*ctx).mbc_type as i32 <= 0x6 {
            if !(*ctx).eram.is_null() {
                *(*ctx).eram.offset((addr as i32 - 0xa000 & 0x1ff) as isize) =
                    (i32::from(value) & 0xf) as u8;
            }
            return;
        }
        if !(*ctx).eram.is_null() && (*ctx).eram_size != 0 {
            *(*ctx).eram.offset(gb_eram_index(ctx, addr) as isize) = value;
        }
        return;
    }
    if (addr as i32) < 0xd000 {
        *(*ctx).wram.offset((i32::from(addr) - 0xc000) as isize) = value;
        return;
    }
    if (addr as i32) < 0xe000 {
        *(*ctx)
            .wram
            .offset(((*ctx).wram_bank as i32 * 0x1000 + (addr as i32 - 0xd000)) as isize) = value;
        return;
    }
    if (addr as i32) < 0xfe00 {
        gbrt_write8_impl(
            ctx,
            (i32::from(addr) - 0x2000) as u16,
            value,
            trigger_oam_bug,
        );
        return;
    }
    if (addr as i32) < 0xff00 {
        gb_sync(ctx);
        if trigger_oam_bug {
            gbrt_trigger_oam_bug_write(ctx, addr);
        }
        if addr as i32 >= 0xfea0 {
            return;
        }
        if gb_ppu_blocks_cpu_oam_write(ctx) {
            gbrt_log_oam_write(
                ctx,
                addr,
                value,
                0,
                b"mode-blocked\0" as *const u8 as *const ::core::ffi::c_char,
            );
            return;
        }
        super::ppu::invalidate_objects();
        *(*ctx).oam.offset((i32::from(addr) - 0xfe00) as isize) = value;
        gbrt_log_oam_write(
            ctx,
            addr,
            value,
            1,
            b"cpu\0" as *const u8 as *const ::core::ffi::c_char,
        );
        return;
    }
    if (addr as i32) < 0xff80 {
        if addr as i32 == 0xff46 {
            gb_sync(ctx);
            if !(*ctx).ppu.is_null() {
                (*((*ctx).ppu as *mut GBPPU)).dma = value;
            }
            *(*ctx).io.add(0x46) = value;
            gbrt_log_dma_start(ctx, value);
            (*ctx).dma.source_high = value;
            if (*ctx).dma.active == 0 {
                (*ctx).dma.active_source_high = value;
                (*ctx).dma.progress = 0;
                (*ctx).dma.cycles_remaining = 640;
            }
            (*ctx).dma.startup_delay = if gb_is_cgb_hardware(ctx) { 8 } else { 5 };
            (*ctx).dma.pending = 1;
            return;
        }
        if addr as i32 == 0xff02 {
            serial_write(ctx, value);
            return;
        }
        if addr as i32 == 0xff4d {
            if gb_is_cgb_mode(ctx) {
                *(*ctx).io.add(0x4d) = (i32::from(value) & 0x1) as u8;
            }
            return;
        }
        if addr as i32 == 0xff4f {
            if gb_is_cgb_mode(ctx) {
                (*ctx).vram_bank = (i32::from(value) & 0x1) as u8;
                *(*ctx).io.add(0x4f) = (0xfe | (*ctx).vram_bank as i32) as u8;
            }
            return;
        }
        if addr as i32 == 0xff51 {
            if gb_is_cgb_mode(ctx) {
                *(*ctx).io.add(0x51) = value;
                (*ctx).hdma.source =
                    ((value as u16 as i32) << 8 | (*ctx).hdma.source as i32 & 0xf0) as u16;
            }
            return;
        }
        if addr as i32 == 0xff52 {
            if gb_is_cgb_mode(ctx) {
                *(*ctx).io.add(0x52) = (i32::from(value) & 0xf0) as u8;
                (*ctx).hdma.source =
                    ((*ctx).hdma.source as i32 & 0xff00 | value as i32 & 0xf0) as u16;
            }
            return;
        }
        if addr as i32 == 0xff53 {
            if gb_is_cgb_mode(ctx) {
                *(*ctx).io.add(0x53) = (i32::from(value) & 0x1f) as u8;
                (*ctx).hdma.dest = (0x8000
                    | (value as u16 as i32 & 0x1f) << 8
                    | (*ctx).hdma.dest as i32 & 0xf0) as u16;
            }
            return;
        }
        if addr as i32 == 0xff54 {
            if gb_is_cgb_mode(ctx) {
                *(*ctx).io.add(0x54) = (i32::from(value) & 0xf0) as u8;
                (*ctx).hdma.dest =
                    (0x8000 | (*ctx).hdma.dest as i32 & 0x1f00 | value as i32 & 0xf0) as u16;
            }
            return;
        }
        if addr as i32 == 0xff55 {
            gb_sync(ctx);
            gb_hdma_start(ctx, value);
            return;
        }
        if addr as i32 == 0xff56 {
            if gb_is_cgb_mode(ctx) {
                *(*ctx).io.add(0x56) = (value as i32 & 0xc1 | 0x3e) as u8;
            }
            return;
        }
        if addr as i32 == 0xff6c {
            if gb_is_cgb_mode(ctx) as i32 != 0 && !(*ctx).ppu.is_null() {
                (*((*ctx).ppu as *mut GBPPU)).opri = (i32::from(value) & 0x1) as u8;
                *(*ctx).io.add(0x6c) =
                    (0xfe | (*((*ctx).ppu as *mut GBPPU)).opri as i32 & 0x1) as u8;
            }
            return;
        }
        if addr as i32 == 0xff72 || addr as i32 == 0xff73 {
            if gb_is_cgb_hardware(ctx) {
                *(*ctx).io.offset((i32::from(addr) - 0xff00) as isize) = value;
            }
            return;
        }
        if addr as i32 == 0xff74 {
            if gb_is_cgb_mode(ctx) {
                *(*ctx).io.add(0x74) = value;
            }
            return;
        }
        if addr as i32 == 0xff75 {
            if gb_is_cgb_hardware(ctx) {
                *(*ctx).io.add(0x75) = (i32::from(value) & 0x70) as u8;
            }
            return;
        }
        if addr as i32 == 0xff76 || addr as i32 == 0xff77 {
            return;
        }
        if addr as i32 == 0xff70 {
            if gb_is_cgb_mode(ctx) {
                (*ctx).wram_bank = (i32::from(value) & 0x7) as u8;
                if (*ctx).wram_bank == 0 {
                    (*ctx).wram_bank = 1;
                }
                *(*ctx).io.add(0x70) = (0xf8 | (*ctx).wram_bank as i32) as u8;
            }
            return;
        }
        if addr as i32 >= 0xff40 && addr as i32 <= 0xff4b
            || addr as i32 >= 0xff68 && addr as i32 <= 0xff6b
        {
            ppu_write_register((*ctx).ppu as *mut GBPPU, ctx, addr, value);
            return;
        }
        if addr as i32 >= 0xff10 && addr as i32 <= 0xff3f {
            gbrt_audio_sync(ctx);
            gb_audio_write(ctx, addr, value);
            return;
        }
        if addr as i32 == 0xff04 {
            gb_timer_write_div(ctx);
            return;
        }
        if addr as i32 == 0xff05 {
            timer_write_counter(ctx, value);
            return;
        }
        if addr as i32 == 0xff06 {
            timer_write_modulo(ctx, value);
            return;
        }
        if addr as i32 == 0xff07 {
            gb_timer_write_tac(ctx, value);
            return;
        }
        if addr as i32 == 0xff0f {
            *(*ctx).io.add(0xf) = (i32::from(value) & 0x1f) as u8;
            return;
        }
        if addr as i32 >= 0xff40 && addr as i32 <= 0xff4b
            || addr as i32 >= 0xff68 && addr as i32 <= 0xff6b
        {
            gb_sync(ctx);
        }
        *(*ctx).io.offset((i32::from(addr) - 0xff00) as isize) = value;
        return;
    }
    if (addr as i32) < 0xffff {
        *(*ctx).hram.offset((i32::from(addr) - 0xff80) as isize) = value;
        return;
    }
    if addr as i32 == 0xffff {
        *(*ctx).io.add(0x80) = value;
        return;
    }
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

// DMG LCD status is a bus signal. Keep its phase separate from interrupt
// generation and VRAM/OAM access restrictions. The core counts dots from
// the scanline scheduler boundary, not from the LY transition.
fn dmg_lcd_read(p: &GBPPU, addr: u16) -> u8 {
    use super::ppu::{LCD_STARTUP_HBLANK, LCD_STARTUP_MODE0, LCD_STARTUP_NONE};
    if p.lcdc & 0x80 == 0 {
        return if addr == 0xff44 { p.ly } else { p.stat | 0x80 };
    }
    let startup = u32::from(p.lcd_startup_phase);
    let horizontal = p.mode == PPU_MODE_HBLANK
        && p.scanline < 143
        && matches!(startup, LCD_STARTUP_NONE | LCD_STARTUP_HBLANK);
    let left = u32::from(p.hblank_length).saturating_sub(p.mode_cycles);
    if addr == 0xff44 {
        // The abbreviated first line lacks the normal early OAM interrupt.
        let lead = if startup == LCD_STARTUP_NONE { 3 } else { 2 };
        return if horizontal && left <= lead {
            p.scanline + 1
        } else {
            p.ly
        };
    }
    // LY advances before mode 2. The transition to mode 3 follows 80
    // dots later. At the right edge allow for an outstanding object stall.
    let mode = match p.mode {
        PPU_MODE_HBLANK if startup == LCD_STARTUP_MODE0 => {
            if p.mode_cycles >= 80 {
                3
            } else {
                0
            }
        }
        PPU_MODE_HBLANK if horizontal && left <= 2 => 2,
        PPU_MODE_HBLANK => 0,
        PPU_MODE_OAM if p.mode_cycles >= 78 => 3,
        PPU_MODE_OAM => 2,
        PPU_MODE_DRAW => {
            let lead = if p.visible_sprite_count > 0 { 3 } else { 2 };
            let remaining = 160u16.saturating_sub(p.draw_x) + u16::from(p.draw_stall);
            if remaining <= lead {
                0
            } else {
                3
            }
        }
        _ => p.visible_mode,
    };
    let coincidence = if p.mode == PPU_MODE_OAM && p.scanline == p.lyc {
        4
    } else if horizontal && left <= 3 {
        0
    } else {
        p.stat & 4
    };
    (p.stat & !7) | coincidence | mode | 128
}
