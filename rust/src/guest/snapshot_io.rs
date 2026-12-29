// Host snapshots. Keep the serialized field order and version checks stable.

unsafe extern "C" fn gbrt_semantic_transaction_outcome_name(
    outcome: GBSemanticTransactionOutcome,
) -> *const ::core::ffi::c_char {
    match outcome as u32 {
        1 => return b"committed\0" as *const u8 as *const ::core::ffi::c_char,
        2 => return b"aborted\0" as *const u8 as *const ::core::ffi::c_char,
        3 => return b"validation_failed\0" as *const u8 as *const ::core::ffi::c_char,
        4 => return b"commit_failed\0" as *const u8 as *const ::core::ffi::c_char,
        _ => return b"none\0" as *const u8 as *const ::core::ffi::c_char,
    };
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_write_state_json(
    ctx: *const GBContext,
    path: *const ::core::ffi::c_char,
) -> bool {
    if ctx.is_null() || path.is_null() || *path.add(0) == 0 {
        return false;
    }
    let file: *mut ::core::ffi::c_void =
        fopen(path, b"wb\0" as *const u8 as *const ::core::ffi::c_char);
    if file.is_null() {
        return false;
    }
    let ppu: *const GBPPU = (*ctx).ppu as *const GBPPU;
    let flags: u8 = ((if (*ctx).f_z as i32 != 0 { 0x80 } else { 0 })
        | (if (*ctx).f_n as i32 != 0 { 0x40 } else { 0 })
        | (if (*ctx).f_h as i32 != 0 { 0x20 } else { 0 })
        | (if (*ctx).f_c as i32 != 0 { 0x10 } else { 0 })) as u8;
    let written: i32 = fprintf(
        file,
        b"{\n  \"a\": %u,\n  \"f\": %u,\n  \"b\": %u,\n  \"c\": %u,\n  \"d\": %u,\n  \"e\": %u,\n  \"h\": %u,\n  \"l\": %u,\n  \"sp\": %u,\n  \"pc\": %u,\n  \"cycles\": %u,\n  \"total_cycles\": %llu,\n  \"completed_frames\": %llu,\n  \"ly\": %u,\n  \"ppu_mode\": %u,\n  \"rtc\": {\"seconds\": %u, \"minutes\": %u, \"hours\": %u, \"day_low\": %u, \"day_high\": %u, \"cycle_remainder\": %llu, \"active\": %s},\n  \"hram_ff80_ff90\": [\0"
            as *const u8 as *const ::core::ffi::c_char,
        (*ctx).af.bytes().a as i32,
        flags as i32,
        (*ctx).bc.bytes().b as i32,
        (*ctx).bc.bytes().c as i32,
        (*ctx).de.bytes().d as i32,
        (*ctx).de.bytes().e as i32,
        (*ctx).hl.bytes().h as i32,
        (*ctx).hl.bytes().l as i32,
        (*ctx).sp as i32,
        (*ctx).pc as i32,
        (*ctx).cycles,
        (*ctx).total_cycles as ::core::ffi::c_ulonglong,
        (*ctx).completed_frames as ::core::ffi::c_ulonglong,
        if !ppu.is_null() {
            (*ppu).ly as i32
        } else {
            0
        },
        if !ppu.is_null() {
            (*ppu).mode as u32
        } else {
            0
        },
        (*ctx).rtc.s as i32,
        (*ctx).rtc.m as i32,
        (*ctx).rtc.h as i32,
        (*ctx).rtc.dl as i32,
        (*ctx).rtc.dh as i32,
        (*ctx).rtc.last_time as ::core::ffi::c_ulonglong,
        if (*ctx).rtc.active as i32 != 0 {
            b"true\0" as *const u8 as *const ::core::ffi::c_char
        } else {
            b"false\0" as *const u8 as *const ::core::ffi::c_char
        },
    ) as i32;
    let mut success: bool = written > 0;
    let mut i: size_t = 0;
    while success as i32 != 0 && i < 17 {
        success = fprintf(
            file,
            b"%s%u\0" as *const u8 as *const ::core::ffi::c_char,
            (if i != 0 {
                b", \0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            *(*ctx).hram.offset(i as isize) as i32,
        ) > 0;
        i = i.wrapping_add(1);
    }
    if success {
        success = fprintf(
            file,
            b"],\n  \"hram_ff80_fffe\": [\0" as *const u8 as *const ::core::ffi::c_char,
        ) > 0;
    }
    let mut i_0: size_t = 0;
    while success as i32 != 0 && i_0 < 0x7f {
        success = fprintf(
            file,
            b"%s%u\0" as *const u8 as *const ::core::ffi::c_char,
            (if i_0 != 0 {
                b", \0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            *(*ctx).hram.offset(i_0 as isize) as i32,
        ) > 0;
        i_0 = i_0.wrapping_add(1);
    }
    if success {
        success = fprintf(
            file,
            b"],\n  \"wram_bank_0_c000_cfff\": [\0" as *const u8 as *const ::core::ffi::c_char,
        ) > 0;
    }
    let mut i_1: size_t = 0;
    while success as i32 != 0 && i_1 < 0x1000 {
        success = fprintf(
            file,
            b"%s%u\0" as *const u8 as *const ::core::ffi::c_char,
            (if i_1 != 0 {
                b", \0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            *(*ctx).wram.offset(i_1 as isize) as i32,
        ) > 0;
        i_1 = i_1.wrapping_add(1);
    }
    if success {
        success = fprintf(
            file,
            b"],\n  \"wram_bank_1_d000_dfff\": [\0" as *const u8 as *const ::core::ffi::c_char,
        ) > 0;
    }
    let mut i_2: size_t = 0;
    while success as i32 != 0 && i_2 < 0x1000 {
        success = fprintf(
            file,
            b"%s%u\0" as *const u8 as *const ::core::ffi::c_char,
            (if i_2 != 0 {
                b", \0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            *(*ctx).wram.offset(0x1000usize.wrapping_add(i_2) as isize) as i32,
        ) > 0;
        i_2 = i_2.wrapping_add(1);
    }
    if success {
        success = fprintf(
            file,
            b"],\n  \"eram_a000_a0ff\": [\0" as *const u8 as *const ::core::ffi::c_char,
        ) > 0;
    }
    let eram_prefix_size: size_t = if (*ctx).eram_size < 0x100 {
        (*ctx).eram_size
    } else {
        0x100
    };
    let mut i_3: size_t = 0;
    while success as i32 != 0 && i_3 < eram_prefix_size {
        success = fprintf(
            file,
            b"%s%u\0" as *const u8 as *const ::core::ffi::c_char,
            (if i_3 != 0 {
                b", \0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            *(*ctx).eram.offset(i_3 as isize) as i32,
        ) > 0;
        i_3 = i_3.wrapping_add(1);
    }
    if success {
        success = fprintf(
            file,
            b"],\n  \"host_configuration\": {\"present\": %s, \"applied\": %s, \"enabled\": %s, \"policy_id\": \"%s\", \"sha256\": \"%s\"},\n  \"semantic_transaction\": {\"sequence\": %llu, \"outcome\": \"%s\", \"dirty_ranges\": [\0"
                as *const u8 as *const ::core::ffi::c_char,
            (if (*ctx).config.host_configuration.present as i32 != 0 {
                b"true\0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"false\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (if (*ctx).config.host_configuration.applied as i32 != 0 {
                b"true\0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"false\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (if (*ctx).config.host_configuration.enabled as i32 != 0 {
                b"true\0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"false\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (if (*ctx).config.host_configuration.present as i32 != 0 {
                &raw const (*ctx).config.host_configuration.policy_id
                    as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (if (*ctx).config.host_configuration.present as i32 != 0 {
                &raw const (*ctx).config.host_configuration.sha256
                    as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (*ctx).semantic_transaction_sequence as ::core::ffi::c_ulonglong,
            gbrt_semantic_transaction_outcome_name((*ctx).semantic_transaction_outcome),
        ) > 0;
    }
    let mut index: size_t = 0;
    while success as i32 != 0 && index < (*ctx).semantic_transaction_dirty_count as size_t {
        let range: *const GBSemanticTransactionRangeMetadata =
            (&raw const (*ctx).semantic_transaction_dirty
                as *const GBSemanticTransactionRangeMetadata)
                .offset(index as isize) as *const GBSemanticTransactionRangeMetadata;
        success = fprintf(
            file,
            b"%s{\"space\": %u, \"bank\": %u, \"address\": %u, \"width\": %u}\0" as *const u8
                as *const ::core::ffi::c_char,
            (if index != 0 {
                b", \0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (*range).space as i32,
            (*range).bank as i32,
            (*range).address as i32,
            (*range).width,
        ) > 0;
        index = index.wrapping_add(1);
    }
    if success {
        success = fprintf(
            file,
            b"]},\n  \"dispatch_fallbacks\": %llu\n}\n\0" as *const u8
                as *const ::core::ffi::c_char,
            (*ctx).total_dispatch_fallbacks as ::core::ffi::c_ulonglong,
        ) > 0;
    }
    success = success as i32 != 0 && fflush(file) == 0 && ferror(file) == 0;
    if fclose(file) != 0 {
        return false;
    }
    if !success {
        remove(path);
    }
    return success;
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_save_state_file(
    ctx: *mut GBContext,
    path: *const ::core::ffi::c_char,
) -> bool {
    if ctx.is_null()
        || path.is_null()
        || *path.add(0) == 0
        || (*ctx).rom.is_null()
        || (*ctx).rom_size == 0
        || (*ctx).wram.is_null()
        || (*ctx).vram.is_null()
        || (*ctx).oam.is_null()
        || (*ctx).hram.is_null()
        || (*ctx).io.is_null()
    {
        return false;
    }
    gbrt_audio_sync(ctx);
    let file: *mut ::core::ffi::c_void =
        fopen(path, b"wb\0" as *const u8 as *const ::core::ffi::c_char);
    if file.is_null() {
        fprintf(
            stderr,
            b"[GBRT] Failed to open savestate for writing: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        return false;
    }
    let apu_state_size: size_t = if !(*ctx).apu.is_null() {
        gb_audio_state_size() as size_t
    } else {
        0
    };
    let mut apu_state: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    let mut success: bool = true;
    let mut header: GBSavestateFileHeader = GBSavestateFileHeader {
        magic: 0,
        version: 0,
        rom_hash: 0,
        rom_size: 0,
        eram_size: 0,
        wram_size: 0,
        vram_size: 0,
        oam_size: 0,
        hram_size: 0,
        io_size: 0,
        ppu_size: 0,
        apu_size: 0,
    };
    memset(
        &raw mut header as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBSavestateFileHeader>() as size_t,
    );
    header.magic = 0x56534247;
    header.version = 9;
    header.rom_hash = gb_context_compute_rom_hash(ctx);
    header.rom_size = (*ctx).rom_size as u32;
    header.eram_size = (*ctx).eram_size as u32;
    header.wram_size = 0x1000usize.wrapping_mul(8) as u32;
    header.vram_size = 0x2000usize.wrapping_mul(2) as u32;
    header.oam_size = 0xa0;
    header.hram_size = 0x7f;
    header.io_size = 0x80usize.wrapping_add(1) as u32;
    header.ppu_size = if !(*ctx).ppu.is_null() {
        ::core::mem::size_of::<GBPPU>() as u32
    } else {
        0
    };
    header.apu_size = apu_state_size as u32;
    let mut core_state: GBSavestateCoreState = GBSavestateCoreState {
        af: 0,
        bc: 0,
        de: 0,
        hl: 0,
        sp: 0,
        pc: 0,
        f_z: 0,
        f_n: 0,
        f_h: 0,
        f_c: 0,
        ime: 0,
        ime_pending: 0,
        halted: 0,
        stopped: 0,
        stop_mode_active: 0,
        halt_bug: 0,
        single_step_mode: 0,
        cgb_double_speed: 0,
        cgb_system_cycle_remainder: 0,
        config: GBConfig {
            model: GB_MODEL_DMG,
            cgb_compatibility_mode: false,
            cartridge_supports_cgb: false,
            cartridge_requires_cgb: false,
            enable_bootrom: false,
            enable_audio: false,
            enable_serial: false,
            speed_percent: 0,
            rtc_unix_time_override_enabled: false,
            rtc_unix_time_override: 0,
            ignore_rtc_persistence: false,
            native_presentation_enabled: false,
            host_configuration: GBHostConfiguration {
                abi_version: 0,
                present: 0,
                applied: 0,
                enabled: 0,
                schema: [0; 64],
                schema_version: 0,
                policy_id: [0; 64],
                offset: 0,
                minimum: 0,
                maximum: 0,
                sha256: [0; 65],
            },
        },
        save_id: [0; 64],
        rom_bank: 0,
        ram_bank: 0,
        wram_bank: 0,
        vram_bank: 0,
        mbc_type: 0,
        ram_enabled: 0,
        mbc_mode: 0,
        rom_bank_low: 0,
        rom_bank_upper: 0,
        mbc1_multicart: 0,
        rtc_mode: 0,
        rtc_reg: 0,
        last_joypad: 0,
        used_dispatch_fallback: 0,
        dispatch_fallback_bank: 0,
        has_unimplemented_interpreter_opcode: 0,
        last_unimplemented_opcode: 0,
        last_unimplemented_bank: 0,
        frame_first_fallback_bank: 0,
        frame_last_fallback_bank: 0,
        dispatch_fallback_addr: 0,
        frame_first_fallback_addr: 0,
        frame_last_fallback_addr: 0,
        div_counter: 0,
        tima_reload_pending: 0,
        dma: DmaState {
            active: 0,
            pending: 0,
            source_high: 0,
            active_source_high: 0,
            progress: 0,
            cycles_remaining: 0,
            startup_delay: 0,
        },
        hdma: HdmaState {
            source: 0,
            dest: 0,
            blocks_remaining: 0,
            active: 0,
            hblank_mode: 0,
            cpu_stall_cycles: 0,
            processing_stall: 0,
        },
        serial_transfer: SerialTransfer {
            active: 0,
            fast_clock: 0,
            cycles_remaining: 0,
        },
        rtc: RtcState {
            s: 0,
            m: 0,
            h: 0,
            dl: 0,
            dh: 0,
            latched_s: 0,
            latched_m: 0,
            latched_h: 0,
            latched_dl: 0,
            latched_dh: 0,
            latch_state: 0,
            last_time: 0,
            active: false,
        },
        cycles: 0,
        total_cycles: 0,
        frame_cycles: 0,
        last_sync_cycles: 0,
        run_cycle_budget: 0,
        run_cycle_budget_start: 0,
        frame_done: 0,
        lcd_off_active: 0,
        lcd_off_start_cycles: 0,
        lcd_off_start_frame_cycles: 0,
        frame_lcd_off_cycles: 0,
        frame_lcd_transition_count: 0,
        frame_lcd_off_span_count: 0,
        last_lcd_off_span_cycles: 0,
        total_lcd_off_cycles: 0,
        total_lcd_transition_count: 0,
        total_lcd_off_span_count: 0,
        frame_dispatch_fallbacks: 0,
        total_dispatch_fallbacks: 0,
        total_interpreter_entries: 0,
        total_interpreter_instructions: 0,
        total_interpreter_cycles: 0,
        frame_interpreter_instructions: 0,
        frame_interpreter_cycles: 0,
        last_unimplemented_addr: 0,
        interpreter_hotspots: [GBInterpreterHotspot {
            valid: 0,
            bank: 0,
            addr: 0,
            entries: 0,
            instructions: 0,
            cycles: 0,
            last_frame: 0,
        }; 16],
        completed_frames: 0,
    };
    gbrt_capture_core_state(ctx, &raw mut core_state);
    if apu_state_size > 0 {
        apu_state = malloc(apu_state_size);
        if apu_state.is_null() || !gb_audio_save_state((*ctx).apu, apu_state, apu_state_size) {
            fprintf(
                stderr,
                b"[GBRT] Failed to serialize APU state for savestate: %s\n\0" as *const u8
                    as *const ::core::ffi::c_char,
                path,
            );
            success = false;
        }
    }
    if success {
        success = gbrt_write_exact(
            file,
            &raw mut header as *const ::core::ffi::c_void,
            ::core::mem::size_of::<GBSavestateFileHeader>() as size_t,
        );
    }
    if success {
        success = gbrt_write_exact(
            file,
            &raw mut core_state as *const ::core::ffi::c_void,
            ::core::mem::size_of::<GBSavestateCoreState>() as size_t,
        );
    }
    if success {
        success = gbrt_write_exact(
            file,
            (*ctx).eram as *const ::core::ffi::c_void,
            (*ctx).eram_size,
        );
    }
    if success {
        success = gbrt_write_exact(
            file,
            (*ctx).wram as *const ::core::ffi::c_void,
            0x1000usize.wrapping_mul(8),
        );
    }
    if success {
        success = gbrt_write_exact(
            file,
            (*ctx).vram as *const ::core::ffi::c_void,
            0x2000usize.wrapping_mul(2),
        );
    }
    if success {
        success = gbrt_write_exact(file, (*ctx).oam as *const ::core::ffi::c_void, 0xa0);
    }
    if success {
        success = gbrt_write_exact(file, (*ctx).hram as *const ::core::ffi::c_void, 0x7f);
    }
    if success {
        success = gbrt_write_exact(
            file,
            (*ctx).io as *const ::core::ffi::c_void,
            0x80usize.wrapping_add(1),
        );
    }
    if success as i32 != 0 && header.ppu_size > 0 {
        success = gbrt_write_exact(file, (*ctx).ppu, ::core::mem::size_of::<GBPPU>() as size_t);
    }
    if success as i32 != 0 && apu_state_size > 0 {
        success = gbrt_write_exact(file, apu_state, apu_state_size);
    }
    if !success {
        fprintf(
            stderr,
            b"[GBRT] Failed to write savestate: %s\n\0" as *const u8 as *const ::core::ffi::c_char,
            path,
        );
    }
    if fclose(file) != 0 {
        success = false;
    }
    if !success {
        remove(path);
    } else {
        printf(
            b"[GBRT] Saved state to %s\n\0" as *const u8 as *const ::core::ffi::c_char,
            path,
        );
    }
    free(apu_state);
    return success;
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_load_state_file(
    ctx: *mut GBContext,
    path: *const ::core::ffi::c_char,
) -> bool {
    if ctx.is_null()
        || path.is_null()
        || *path.add(0) == 0
        || (*ctx).rom.is_null()
        || (*ctx).rom_size == 0
        || (*ctx).wram.is_null()
        || (*ctx).vram.is_null()
        || (*ctx).oam.is_null()
        || (*ctx).hram.is_null()
        || (*ctx).io.is_null()
    {
        return false;
    }
    let file: *mut ::core::ffi::c_void =
        fopen(path, b"rb\0" as *const u8 as *const ::core::ffi::c_char);
    if file.is_null() {
        fprintf(
            stderr,
            b"[GBRT] Failed to open savestate for reading: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        return false;
    }
    let mut success: bool = true;
    let mut header: GBSavestateFileHeader = GBSavestateFileHeader {
        magic: 0,
        version: 0,
        rom_hash: 0,
        rom_size: 0,
        eram_size: 0,
        wram_size: 0,
        vram_size: 0,
        oam_size: 0,
        hram_size: 0,
        io_size: 0,
        ppu_size: 0,
        apu_size: 0,
    };
    memset(
        &raw mut header as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBSavestateFileHeader>() as size_t,
    );
    let mut core_state: GBSavestateCoreState = GBSavestateCoreState {
        af: 0,
        bc: 0,
        de: 0,
        hl: 0,
        sp: 0,
        pc: 0,
        f_z: 0,
        f_n: 0,
        f_h: 0,
        f_c: 0,
        ime: 0,
        ime_pending: 0,
        halted: 0,
        stopped: 0,
        stop_mode_active: 0,
        halt_bug: 0,
        single_step_mode: 0,
        cgb_double_speed: 0,
        cgb_system_cycle_remainder: 0,
        config: GBConfig {
            model: GB_MODEL_DMG,
            cgb_compatibility_mode: false,
            cartridge_supports_cgb: false,
            cartridge_requires_cgb: false,
            enable_bootrom: false,
            enable_audio: false,
            enable_serial: false,
            speed_percent: 0,
            rtc_unix_time_override_enabled: false,
            rtc_unix_time_override: 0,
            ignore_rtc_persistence: false,
            native_presentation_enabled: false,
            host_configuration: GBHostConfiguration {
                abi_version: 0,
                present: 0,
                applied: 0,
                enabled: 0,
                schema: [0; 64],
                schema_version: 0,
                policy_id: [0; 64],
                offset: 0,
                minimum: 0,
                maximum: 0,
                sha256: [0; 65],
            },
        },
        save_id: [0; 64],
        rom_bank: 0,
        ram_bank: 0,
        wram_bank: 0,
        vram_bank: 0,
        mbc_type: 0,
        ram_enabled: 0,
        mbc_mode: 0,
        rom_bank_low: 0,
        rom_bank_upper: 0,
        mbc1_multicart: 0,
        rtc_mode: 0,
        rtc_reg: 0,
        last_joypad: 0,
        used_dispatch_fallback: 0,
        dispatch_fallback_bank: 0,
        has_unimplemented_interpreter_opcode: 0,
        last_unimplemented_opcode: 0,
        last_unimplemented_bank: 0,
        frame_first_fallback_bank: 0,
        frame_last_fallback_bank: 0,
        dispatch_fallback_addr: 0,
        frame_first_fallback_addr: 0,
        frame_last_fallback_addr: 0,
        div_counter: 0,
        tima_reload_pending: 0,
        dma: DmaState {
            active: 0,
            pending: 0,
            source_high: 0,
            active_source_high: 0,
            progress: 0,
            cycles_remaining: 0,
            startup_delay: 0,
        },
        hdma: HdmaState {
            source: 0,
            dest: 0,
            blocks_remaining: 0,
            active: 0,
            hblank_mode: 0,
            cpu_stall_cycles: 0,
            processing_stall: 0,
        },
        serial_transfer: SerialTransfer {
            active: 0,
            fast_clock: 0,
            cycles_remaining: 0,
        },
        rtc: RtcState {
            s: 0,
            m: 0,
            h: 0,
            dl: 0,
            dh: 0,
            latched_s: 0,
            latched_m: 0,
            latched_h: 0,
            latched_dl: 0,
            latched_dh: 0,
            latch_state: 0,
            last_time: 0,
            active: false,
        },
        cycles: 0,
        total_cycles: 0,
        frame_cycles: 0,
        last_sync_cycles: 0,
        run_cycle_budget: 0,
        run_cycle_budget_start: 0,
        frame_done: 0,
        lcd_off_active: 0,
        lcd_off_start_cycles: 0,
        lcd_off_start_frame_cycles: 0,
        frame_lcd_off_cycles: 0,
        frame_lcd_transition_count: 0,
        frame_lcd_off_span_count: 0,
        last_lcd_off_span_cycles: 0,
        total_lcd_off_cycles: 0,
        total_lcd_transition_count: 0,
        total_lcd_off_span_count: 0,
        frame_dispatch_fallbacks: 0,
        total_dispatch_fallbacks: 0,
        total_interpreter_entries: 0,
        total_interpreter_instructions: 0,
        total_interpreter_cycles: 0,
        frame_interpreter_instructions: 0,
        frame_interpreter_cycles: 0,
        last_unimplemented_addr: 0,
        interpreter_hotspots: [GBInterpreterHotspot {
            valid: 0,
            bank: 0,
            addr: 0,
            entries: 0,
            instructions: 0,
            cycles: 0,
            last_frame: 0,
        }; 16],
        completed_frames: 0,
    };
    memset(
        &raw mut core_state as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBSavestateCoreState>() as size_t,
    );
    let mut eram_data: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    let mut wram_data: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    let mut vram_data: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    let mut oam_data: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    let mut hram_data: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    let mut io_data: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    let mut ppu_data: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    let mut apu_data: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    if !gbrt_read_exact(
        file,
        &raw mut header as *mut ::core::ffi::c_void,
        ::core::mem::size_of::<GBSavestateFileHeader>() as size_t,
    ) {
        fprintf(
            stderr,
            b"[GBRT] Failed to read savestate header: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        success = false;
    }
    let expected_rom_hash: u64 = gb_context_compute_rom_hash(ctx) as u64;
    let expected_apu_size: size_t = if !(*ctx).apu.is_null() {
        gb_audio_state_size() as size_t
    } else {
        0
    };
    if success as i32 != 0 && header.magic != 0x56534247 {
        fprintf(
            stderr,
            b"[GBRT] Savestate has invalid magic: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        success = false;
    }
    if success as i32 != 0 && header.version != 9 {
        fprintf(
            stderr,
            b"[GBRT] Savestate version mismatch for %s (got %u, expected %u)\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
            header.version,
            9,
        );
        success = false;
    }
    if success as i32 != 0
        && (header.rom_size != (*ctx).rom_size as u32 || header.rom_hash != expected_rom_hash)
    {
        fprintf(
            stderr,
            b"[GBRT] Savestate ROM mismatch for %s\n\0" as *const u8 as *const ::core::ffi::c_char,
            path,
        );
        success = false;
    }
    if success as i32 != 0
        && (header.eram_size != (*ctx).eram_size as u32
            || header.wram_size != 0x1000u32.wrapping_mul(8)
            || header.vram_size != 0x2000u32.wrapping_mul(2)
            || header.oam_size != 0xa0
            || header.hram_size != 0x7f
            || header.io_size != 0x80u32.wrapping_add(1))
    {
        fprintf(
            stderr,
            b"[GBRT] Savestate memory layout mismatch for %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        success = false;
    }
    if success as i32 != 0
        && header.ppu_size
            != (if !(*ctx).ppu.is_null() {
                ::core::mem::size_of::<GBPPU>() as u32
            } else {
                0
            })
    {
        fprintf(
            stderr,
            b"[GBRT] Savestate PPU layout mismatch for %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        success = false;
    }
    if success as i32 != 0 && header.apu_size != expected_apu_size as u32 {
        fprintf(
            stderr,
            b"[GBRT] Savestate APU layout mismatch for %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        success = false;
    }
    if success {
        success = gbrt_read_exact(
            file,
            &raw mut core_state as *mut ::core::ffi::c_void,
            ::core::mem::size_of::<GBSavestateCoreState>() as size_t,
        );
    }
    if !success {
        fclose(file);
        return false;
    }
    if (*ctx).eram_size > 0 {
        eram_data = malloc((*ctx).eram_size);
        success =
            !eram_data.is_null() && gbrt_read_exact(file, eram_data, (*ctx).eram_size) as i32 != 0;
    }
    if success {
        wram_data = malloc(0x1000usize.wrapping_mul(8));
        success = !wram_data.is_null()
            && gbrt_read_exact(file, wram_data, 0x1000usize.wrapping_mul(8)) as i32 != 0;
    }
    if success {
        vram_data = malloc(0x2000usize.wrapping_mul(2));
        success = !vram_data.is_null()
            && gbrt_read_exact(file, vram_data, 0x2000usize.wrapping_mul(2)) as i32 != 0;
    }
    if success {
        oam_data = malloc(0xa0);
        success = !oam_data.is_null() && gbrt_read_exact(file, oam_data, 0xa0) as i32 != 0;
    }
    if success {
        hram_data = malloc(0x7f);
        success = !hram_data.is_null() && gbrt_read_exact(file, hram_data, 0x7f) as i32 != 0;
    }
    if success {
        io_data = malloc(0x80usize.wrapping_add(1));
        success = !io_data.is_null()
            && gbrt_read_exact(file, io_data, 0x80usize.wrapping_add(1)) as i32 != 0;
    }
    if success as i32 != 0 && header.ppu_size > 0 {
        ppu_data = malloc(header.ppu_size as size_t);
        success = !ppu_data.is_null()
            && gbrt_read_exact(file, ppu_data, header.ppu_size as size_t) as i32 != 0;
    }
    if success as i32 != 0 && header.apu_size > 0 {
        apu_data = malloc(header.apu_size as size_t);
        success = !apu_data.is_null()
            && gbrt_read_exact(file, apu_data, header.apu_size as size_t) as i32 != 0;
    }
    fclose(file);
    if !success {
        fprintf(
            stderr,
            b"[GBRT] Failed to load savestate data: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        free(eram_data);
        free(wram_data);
        free(vram_data);
        free(oam_data);
        free(hram_data);
        free(io_data);
        free(ppu_data);
        free(apu_data);
        return false;
    }
    if (*ctx).eram_size > 0 {
        memcpy(
            (*ctx).eram as *mut ::core::ffi::c_void,
            eram_data,
            (*ctx).eram_size,
        );
    }
    memcpy(
        (*ctx).wram as *mut ::core::ffi::c_void,
        wram_data,
        0x1000usize.wrapping_mul(8),
    );
    memcpy(
        (*ctx).vram as *mut ::core::ffi::c_void,
        vram_data,
        0x2000usize.wrapping_mul(2),
    );
    memcpy((*ctx).oam as *mut ::core::ffi::c_void, oam_data, 0xa0);
    memcpy((*ctx).hram as *mut ::core::ffi::c_void, hram_data, 0x7f);
    memcpy(
        (*ctx).io as *mut ::core::ffi::c_void,
        io_data,
        0x80usize.wrapping_add(1),
    );
    extern "C" {
        #[link_name = "s3_invalidate_lines"]
        fn s3_invalidate_lines_0();
    }
    s3_invalidate_lines_0();
    if header.ppu_size > 0 && !(*ctx).ppu.is_null() {
        memcpy((*ctx).ppu, ppu_data, header.ppu_size as size_t);
    }
    if header.apu_size > 0
        && !(*ctx).apu.is_null()
        && !gb_audio_load_state((*ctx).apu, apu_data, header.apu_size as size_t)
    {
        fprintf(
            stderr,
            b"[GBRT] Failed to restore APU state from savestate: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        free(eram_data);
        free(wram_data);
        free(vram_data);
        free(oam_data);
        free(hram_data);
        free(io_data);
        free(ppu_data);
        free(apu_data);
        return false;
    }
    gbrt_restore_core_state(ctx, &raw mut core_state);
    (*ctx).audio_pending_cpu_cycles = 0;
    (*ctx).audio_cycles_until_event = 0;
    (*ctx).audio_pending_old_div = (*ctx).div_counter;
    (*ctx).audio_pending_system_cycle_remainder =
        ((*ctx).cgb_system_cycle_remainder as u32 & 1) as u8;
    (*ctx).audio_pending_double_speed = (if (*ctx).cgb_double_speed as i32 != 0 {
        1
    } else {
        0
    }) as u8;
    free(eram_data);
    free(wram_data);
    free(vram_data);
    free(oam_data);
    free(hram_data);
    free(io_data);
    free(ppu_data);
    free(apu_data);
    printf(
        b"[GBRT] Loaded state from %s\n\0" as *const u8 as *const ::core::ffi::c_char,
        path,
    );
    return true;
}
