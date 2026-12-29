// Context ownership, reset and cartridge mapping. The board leases one PPU and WRAM pool.

#[no_mangle]
pub unsafe extern "C" fn gb_context_create(config: *const GBConfig) -> *mut GBContext {
    gbrt_load_ppu_trace_config();
    let ctx: *mut GBContext =
        calloc(1, ::core::mem::size_of::<GBContext>() as size_t) as *mut GBContext;
    if ctx.is_null() {
        return ::core::ptr::null_mut::<GBContext>();
    }
    (*ctx).config = if !config.is_null() {
        *config
    } else {
        gb_default_config()
    };
    if !gb_is_cgb_hardware(ctx) {
        (*ctx).config.cgb_compatibility_mode = false;
    }
    if !leased_ppu {
        memset(
            &raw mut local_wram as *mut u8 as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[u8; 32768]>() as size_t,
        );
        (*ctx).wram = &raw mut local_wram as *mut u8;
    } else {
        (*ctx).wram = calloc(1, (0x1000 * 8) as size_t) as *mut u8;
    }
    (*ctx).vram = calloc(1, (0x2000 * 2) as size_t) as *mut u8;
    (*ctx).oam = calloc(1, 0xa0) as *mut u8;
    (*ctx).hram = calloc(1, 0x7f) as *mut u8;
    (*ctx).io = calloc(1, (0x80 + 1) as size_t) as *mut u8;
    if (*ctx).wram.is_null()
        || (*ctx).vram.is_null()
        || (*ctx).oam.is_null()
        || (*ctx).hram.is_null()
        || (*ctx).io.is_null()
    {
        gb_context_destroy(ctx);
        return ::core::ptr::null_mut::<GBContext>();
    }
    let mut ppu: *mut GBPPU = ::core::ptr::null_mut::<GBPPU>();
    if !leased_ppu {
        leased_ppu = true;
        ppu = &raw mut local_ppu;
        memset(
            ppu as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<GBPPU>() as size_t,
        );
    } else {
        ppu = calloc(1, ::core::mem::size_of::<GBPPU>() as size_t) as *mut GBPPU;
    }
    if !ppu.is_null() {
        ppu_init(ppu);
        (*ctx).ppu = ppu as *mut ::core::ffi::c_void;
    }
    if (*ctx).config.enable_audio {
        (*ctx).apu = gb_audio_create();
        audio_stats_init();
    }
    gb_rtc_reset(ctx);
    gb_context_reset(ctx, true);
    if !gbrt_trace_filename.is_null() {
        (*ctx).trace_file = fopen(
            gbrt_trace_filename,
            b"w\0" as *const u8 as *const ::core::ffi::c_char,
        ) as *mut ::core::ffi::c_void;
        if !(*ctx).trace_file.is_null() {
            (*ctx).trace_entries_enabled = true;
            fprintf(
                stderr,
                b"[GBRT] Tracing entry points to %s\n\0" as *const u8 as *const ::core::ffi::c_char,
                gbrt_trace_filename,
            );
        }
    }
    if !gbrt_ppu_trace_filename.is_null() {
        (*ctx).ppu_trace_file = fopen(
            gbrt_ppu_trace_filename,
            b"w\0" as *const u8 as *const ::core::ffi::c_char,
        ) as *mut ::core::ffi::c_void;
        if !(*ctx).ppu_trace_file.is_null() {
            fprintf(
                stderr,
                b"[GBRT] Tracing PPU state to %s (frames %llu-%llu)\n\0" as *const u8
                    as *const ::core::ffi::c_char,
                gbrt_ppu_trace_filename,
                gbrt_ppu_trace_start_frame as ::core::ffi::c_ulonglong,
                gbrt_ppu_trace_end_frame as ::core::ffi::c_ulonglong,
            );
        }
    }
    return ctx;
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_set_host_configuration_service(
    ctx: *mut GBContext,
    contract: *const GBHostConfigurationContract,
    path: *const ::core::ffi::c_char,
) {
    if ctx.is_null() {
        return;
    }
    (*ctx).host_configuration_contract = if !contract.is_null() {
        *contract
    } else {
        GBHostConfigurationContract {
            abi_version: 0,
            schema: ::core::ptr::null::<::core::ffi::c_char>(),
            schema_version: 0,
            policy_id: ::core::ptr::null::<::core::ffi::c_char>(),
            offset_minimum: 0,
            offset_maximum: 0,
            value_minimum: 0,
            value_maximum: 0,
        }
    };
    (*ctx).host_configuration_path = if !path.is_null() && *path.add(0) as i32 != '\0' as i32 {
        path
    } else {
        ::core::ptr::null::<::core::ffi::c_char>()
    };
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_destroy(ctx: *mut GBContext) {
    if ctx.is_null() {
        return;
    }
    gbrt_port_detach(ctx);
    gbrt_data_mod_unload(ctx);
    if !(*ctx).eram.is_null()
        && (*ctx).callbacks.save_battery_ram.is_some()
        && !(*ctx).persistence_load_failed
    {
        gb_context_save_ram(ctx);
    } else if (*ctx).persistence_load_failed {
        fprintf(
            stderr,
            b"[GBRT] Automatic persistence save suppressed because persisted data was rejected during load\n\0"
                as *const u8 as *const ::core::ffi::c_char,
        );
    }
    if !(*ctx).trace_file.is_null() {
        fclose((*ctx).trace_file as *mut ::core::ffi::c_void);
    }
    if !(*ctx).ppu_trace_file.is_null() {
        fclose((*ctx).ppu_trace_file as *mut ::core::ffi::c_void);
    }
    if (*ctx).wram != &raw mut local_wram as *mut u8 {
        free((*ctx).wram as *mut ::core::ffi::c_void);
    }
    free((*ctx).vram as *mut ::core::ffi::c_void);
    free((*ctx).oam as *mut ::core::ffi::c_void);
    free((*ctx).hram as *mut ::core::ffi::c_void);
    free((*ctx).io as *mut ::core::ffi::c_void);
    if !(*ctx).eram.is_null() {
        free((*ctx).eram as *mut ::core::ffi::c_void);
    }
    if (*ctx).ppu == &raw mut local_ppu as *mut ::core::ffi::c_void {
        leased_ppu = false;
    } else if !(*ctx).ppu.is_null() {
        free((*ctx).ppu);
    }
    if !(*ctx).apu.is_null() {
        gb_audio_destroy((*ctx).apu);
    }
    free(ctx as *mut ::core::ffi::c_void);
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_reset(ctx: *mut GBContext, skip_bootrom: bool) {
    if ctx.is_null() {
        return;
    }
    if !(*ctx).apu.is_null() {
        gb_audio_reset((*ctx).apu);
    }
    if !gb_is_cgb_hardware(ctx) {
        (*ctx).config.cgb_compatibility_mode = false;
    }
    (*ctx).dma.active = 0;
    (*ctx).dma.pending = 0;
    (*ctx).dma.source_high = 0;
    (*ctx).dma.active_source_high = 0;
    (*ctx).dma.progress = 0;
    (*ctx).dma.cycles_remaining = 0;
    (*ctx).dma.startup_delay = 0;
    memset(
        &raw mut (*ctx).hdma as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<HdmaState>() as size_t,
    );
    (*ctx).halt_bug = 0;
    (*ctx).ime = 0;
    (*ctx).ime_pending = 0;
    (*ctx).halted = 0;
    (*ctx).control.bytes.stopped = 0;
    (*ctx).stop_mode_active = 0;
    (*ctx).control.bytes.single_step_mode = 0;
    (*ctx).cgb_double_speed = 0;
    (*ctx).cgb_system_cycle_remainder = 0;
    (*ctx).audio_pending_cpu_cycles = 0;
    (*ctx).audio_cycles_until_event = 0;
    (*ctx).audio_pending_old_div = 0;
    (*ctx).audio_pending_system_cycle_remainder = 0;
    (*ctx).audio_pending_double_speed = 0;
    memset(
        &raw mut (*ctx).serial_transfer as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<SerialTransfer>() as size_t,
    );
    (*ctx).last_joypad = 0xff;
    (*ctx).used_dispatch_fallback = 0;
    (*ctx).dispatch_fallback_bank = 0;
    (*ctx).dispatch_fallback_addr = 0;
    (*ctx).completed_frames = 0;
    (*ctx).frame_dispatch_fallbacks = 0;
    (*ctx).total_dispatch_fallbacks = 0;
    (*ctx).frame_first_fallback_bank = 0;
    (*ctx).frame_first_fallback_addr = 0;
    (*ctx).frame_last_fallback_bank = 0;
    (*ctx).frame_last_fallback_addr = 0;
    (*ctx).total_interpreter_entries = 0;
    (*ctx).total_interpreter_instructions = 0;
    (*ctx).total_interpreter_cycles = 0;
    (*ctx).frame_interpreter_instructions = 0;
    (*ctx).frame_interpreter_cycles = 0;
    (*ctx).has_unimplemented_interpreter_opcode = 0;
    (*ctx).last_unimplemented_opcode = 0;
    (*ctx).last_unimplemented_bank = 0;
    (*ctx).last_unimplemented_addr = 0;
    memset(
        &raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot
            as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[GBInterpreterHotspot; 16]>() as size_t,
    );
    memset(
        &raw mut (*ctx).dispatch_fallback_sites as *mut GBDispatchFallbackSite
            as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[GBDispatchFallbackSite; 256]>() as size_t,
    );
    (*ctx).dispatch_fallback_site_count = 0;
    (*ctx).dispatch_fallback_sites_dropped = 0;
    (*ctx).lcd_off_active = 0;
    (*ctx).lcd_off_start_cycles = 0;
    (*ctx).lcd_off_start_frame_cycles = 0;
    (*ctx).frame_lcd_off_cycles = 0;
    (*ctx).frame_lcd_transition_count = 0;
    (*ctx).frame_lcd_off_span_count = 0;
    (*ctx).last_lcd_off_span_cycles = 0;
    (*ctx).total_lcd_off_cycles = 0;
    (*ctx).total_lcd_transition_count = 0;
    (*ctx).total_lcd_off_span_count = 0;
    gbrt_reset_performance_counters(ctx);
    (*ctx).rtc_mode = 0;
    (*ctx).rtc_reg = 0;
    (*ctx).ram_enabled = 0;
    (*ctx).mbc_mode = 0;
    (*ctx).rom_bank_low = 1;
    (*ctx).rom_bank_upper = 0;
    (*ctx).rom_bank = 1;
    (*ctx).ram_bank = 0;
    (*ctx).wram_bank = 1;
    (*ctx).vram_bank = 0;
    memset(
        (*ctx).io as *mut ::core::ffi::c_void,
        0,
        (0x80 + 1) as size_t,
    );
    if skip_bootrom {
        if (*ctx).config.model == GB_MODEL_DMG {
            super::audio::dmg_boot_audio((*ctx).apu);
        }
        (*ctx).pc = 0x100;
        (*ctx).sp = 0xfffe;
        if gb_is_cgb_mode(ctx) {
            (*ctx).af.word = 0x1180;
            (*ctx).bc.word = 0;
            (*ctx).de.word = 0xff56;
            (*ctx).hl.word = 0xd;
            (*ctx).div_counter = 0;
        } else if gb_is_cgb_compat_mode(ctx) {
            let compat_b: u8 = gb_compute_cgb_compat_b(ctx);
            (*ctx).af.word = 0x1180;
            (*ctx).bc.word = compat_b as u16;
            (*ctx).de.word = 0x8;
            (*ctx).hl.word = (if compat_b as i32 == 0x43 || compat_b as i32 == 0x58 {
                0x991a
            } else {
                0x7c
            }) as u16;
            (*ctx).div_counter = 0;
        } else {
            (*ctx).af.word = 0x1b0;
            (*ctx).bc.word = 0x13;
            (*ctx).de.word = 0xd8;
            (*ctx).hl.word = 0x14d;
            (*ctx).div_counter = 0xabcc;
        }
        (*ctx).unpack_flags();
        *(*ctx).io.add(0) = 0xcf;
        *(*ctx).io.add(0x1) = 0;
        *(*ctx).io.add(0x2) = (if gb_is_cgb_hardware(ctx) as i32 != 0 {
            0x7f
        } else {
            0x7e
        }) as u8;
        *(*ctx).io.add(0x4) = ((*ctx).div_counter as i32 >> 8) as u8;
        *(*ctx).io.add(0x5) = 0;
        *(*ctx).io.add(0x6) = 0;
        *(*ctx).io.add(0x7) = 0xf8;
        *(*ctx).io.add(0xf) = 0xe1;
        *(*ctx).io.add(0x10) = 0x80;
        *(*ctx).io.add(0x11) = 0xbf;
        *(*ctx).io.add(0x12) = 0xf3;
        *(*ctx).io.add(0x13) = 0xff;
        *(*ctx).io.add(0x14) = 0xbf;
        *(*ctx).io.add(0x16) = 0x3f;
        *(*ctx).io.add(0x17) = 0;
        *(*ctx).io.add(0x18) = 0xff;
        *(*ctx).io.add(0x19) = 0xbf;
        *(*ctx).io.add(0x1a) = 0x7f;
        *(*ctx).io.add(0x1b) = 0xff;
        *(*ctx).io.add(0x1c) = 0x9f;
        *(*ctx).io.add(0x1d) = 0xff;
        *(*ctx).io.add(0x1e) = 0xbf;
        *(*ctx).io.add(0x20) = 0xff;
        *(*ctx).io.add(0x21) = 0;
        *(*ctx).io.add(0x22) = 0;
        *(*ctx).io.add(0x23) = 0xbf;
        *(*ctx).io.add(0x24) = 0x77;
        *(*ctx).io.add(0x25) = 0xf3;
        *(*ctx).io.add(0x26) = 0xf1;
        *(*ctx).io.add(0x46) = (if gb_is_cgb_hardware(ctx) as i32 != 0 {
            0
        } else {
            0xff
        }) as u8;
        if gb_is_cgb_hardware(ctx) {
            *(*ctx).io.add(0x4d) = 0x7e;
            *(*ctx).io.add(0x4f) = 0xfe;
            *(*ctx).io.add(0x51) = 0xff;
            *(*ctx).io.add(0x52) = 0xff;
            *(*ctx).io.add(0x53) = 0xff;
            *(*ctx).io.add(0x54) = 0xff;
            *(*ctx).io.add(0x55) = 0xff;
            *(*ctx).io.add(0x56) = 0x3e;
            *(*ctx).io.add(0x68) = 0xc0;
            *(*ctx).io.add(0x6a) = 0xc0;
            *(*ctx).io.add(0x70) = 0xf8;
        }
        *(*ctx).io.add(0x80) = 0;
    }
    if !(*ctx).ppu.is_null() {
        ppu_reset((*ctx).ppu as *mut GBPPU, ctx);
        // Skip to the final four dots of line 153 for the DMG boot handoff.
        // Advance only the display. DIV and CPU time are already initialized.
        if skip_bootrom && (*ctx).config.model == GB_MODEL_DMG {
            ppu_tick((*ctx).ppu.cast(), ctx, 4096);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_load_rom(
    ctx: *mut GBContext,
    data: *const u8,
    size: size_t,
) -> bool {
    gbrt_data_mod_unload(ctx);
    if data.is_null() || size < 0x150 {
        return false;
    }
    (*ctx).rom = data as *mut u8;
    (*ctx).rom_size = size;
    gb_rtc_reset(ctx);
    if size > 0x149 {
        let type_0: u8 = *(*ctx).rom.add(0x147);
        let mut ram_size_code: u8 = *(*ctx).rom.add(0x149);
        (*ctx).mbc_type = type_0;
        (*ctx).mbc1_multicart = (type_0 as i32 >= 0x1
            && type_0 as i32 <= 0x3
            && gb_detect_mbc1_multicart((*ctx).rom, (*ctx).rom_size) as i32 != 0)
            as i32 as u8;
        let has_battery: bool = gb_cart_type_has_battery(type_0);
        let mut ram_bytes: size_t = 0;
        if type_0 as i32 == 0x5 || type_0 as i32 == 0x6 {
            ram_bytes = 512;
            ram_size_code = 0;
        } else {
            match ram_size_code as i32 {
                0 => {
                    ram_bytes = 0;
                }
                1 => {
                    ram_bytes = (2 * 1024) as size_t;
                }
                2 => {
                    ram_bytes = (8 * 1024) as size_t;
                }
                3 => {
                    ram_bytes = (32 * 1024) as size_t;
                }
                4 => {
                    ram_bytes = (128 * 1024) as size_t;
                }
                5 => {
                    ram_bytes = (64 * 1024) as size_t;
                }
                _ => {
                    ram_bytes = 0;
                }
            }
        }
        if !(*ctx).eram.is_null() {
            free((*ctx).eram as *mut ::core::ffi::c_void);
        }
        (*ctx).eram = ::core::ptr::null_mut::<u8>();
        (*ctx).eram_size = 0;
        if ram_bytes > 0 {
            // Keep the cartridge contents and the original ownership contract.
            // A failed external allocation falls back to the normal allocator.
            #[cfg(all(target_arch = "xtensa", cart_psram))]
            if ram_bytes >= 8192 {
                extern "C" {
                    fn heap_caps_calloc(n: usize, size: usize, caps: u32) -> *mut u8;
                }
                (*ctx).eram = heap_caps_calloc(1, ram_bytes, (1 << 10) | (1 << 2));
                printf(b"cart_psram=%u\n\0".as_ptr().cast(), (!(*ctx).eram.is_null()) as u32);
            }
            if (*ctx).eram.is_null() {
                (*ctx).eram = calloc(1, ram_bytes) as *mut u8;
            }
            if !(*ctx).eram.is_null() {
                (*ctx).eram_size = ram_bytes;
                printf(
                    b"[GBRT] Allocated %zu bytes for External RAM\n\0" as *const u8
                        as *const ::core::ffi::c_char,
                    ram_bytes,
                );
                if has_battery {
                    gb_context_try_load_battery_ram(ctx);
                    gb_context_try_load_rtc(ctx);
                }
            }
        }
    }
    return true;
}
