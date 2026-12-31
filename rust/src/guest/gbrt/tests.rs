#[cfg(test)]
mod sprite_tests {
    #[no_mangle]
    unsafe extern "C" fn game_audio_submit(_: *const i16, _: usize) {
        unreachable!()
    }

    #[test]
    fn sprite_index_tracks_writes_and_height() {
        super::super::ppu::tile_tests::check_sprite_index(
            super::gb_write8,
            super::gb_dma_advance_active,
            [
                super::gbrt_trigger_oam_bug_read,
                super::gbrt_trigger_oam_bug_write,
            ],
        );
    }
}

#[cfg(test)]
mod sync_window_tests {
    use super::*;

    #[test]
    fn reservation_stops_before_vblank_and_obeys_earlier_deadlines() {
        let _guard = super::super::ppu::tile_tests::VIDEO.lock().unwrap();
        // SAFETY: VIDEO guards the PPU state. Both the 129 IO bytes and local PPU outlive the CPU probes.
        unsafe {
            let mut cpu: GBContext = core::mem::zeroed();
            let mut ppu: GBPPU = core::mem::zeroed();
            let mut io = [0u8; 129];
            cpu.io = io.as_mut_ptr();
            cpu.ppu = (&raw mut ppu).cast();
            ppu.lcdc = 0x91;
            for line in [0, 1, 141, 142, 143] {
                ppu.scanline = line;
                for draw in [172, 179, 207, 289] {
                    ppu.hblank_length = 376 - draw;
                    for dot in 0..456u32 {
                        check_dot(&mut cpu, line, draw, dot);
                    }
                }
            }
            ppu.mode = PPU_MODE_DRAW;
            ppu.mode_cycles = 13;
            cpu.run_cycle_budget = 24;
            assert_eq!(s3_window(&mut cpu), 24);
            cpu.ime = 1;
            io[128] = 2;
            assert_eq!(s3_window(&mut cpu), 1);
            ppu.visible_mode = PPU_MODE_DRAW as u8;
            assert_eq!(s3_window(&mut cpu), 24);
            ppu.draw_x = 151;
            assert_eq!(s3_window(&mut cpu), 9);
            ppu.mode = PPU_MODE_HBLANK;
            ppu.visible_mode = PPU_MODE_HBLANK as u8;
            ppu.hblank_length = 87;
            ppu.mode_cycles = 80;
            ppu.scanline = 142;
            assert_eq!(s3_window(&mut cpu), 6);
            io[15] = 2;
            assert_eq!(s3_window(&mut cpu), 0);
            io[128] = 0;
            cpu.dma.pending = 1;
            assert_eq!(s3_window(&mut cpu), 0);
        }
    }
    #[test]
    fn pending_interrupts_block_only_serviceable_windows() {
        let _guard = super::super::ppu::tile_tests::VIDEO.lock().unwrap();
        // SAFETY: The local CPU borrows the complete interrupt register bank and PPU under VIDEO.
        unsafe {
            let mut cpu: GBContext = core::mem::zeroed();
            let mut ppu: GBPPU = core::mem::zeroed();
            let mut io = [0u8; 129];
            cpu.io = io.as_mut_ptr();
            cpu.ppu = (&raw mut ppu).cast();
            ppu.lcdc = 0x91;
            ppu.mode = PPU_MODE_OAM;
            ppu.scanline = 143;
            for mask in [1, 2, 4, 8, 16, 31] {
                io[128] = mask;
                io[15] = mask;
                cpu.ime = 1;
                assert_eq!(s3_window(&mut cpu), 0);
                cpu.ime = 0;
                assert_eq!(s3_window(&mut cpu), 456);
                cpu.ime_pending = 1;
                assert_eq!(s3_window(&mut cpu), 0);
                cpu.ime_pending = 0;
                cpu.halted = 1;
                assert_eq!(s3_window(&mut cpu), 0);
                cpu.halted = 0;
            }
            io[7] = 4;
            assert_eq!(s3_window(&mut cpu), 0);
        }
    }

    unsafe fn check_dot(cpu: &mut GBContext, line: u8, draw: u16, dot: u32) {
        let blank = 80 + u32::from(draw);
        // Use the same pointer as s3_window. A second exclusive borrow invalidates cpu.ppu.
        let ppu = cpu.ppu.cast::<GBPPU>();
        ((*ppu).mode, (*ppu).mode_cycles) = if dot < 80 {
            (PPU_MODE_OAM, dot)
        } else if dot < blank {
            (PPU_MODE_DRAW, dot - 80)
        } else {
            (PPU_MODE_HBLANK, dot - blank)
        };
        let left = (144 - u32::from(line)) * 456 - dot;
        assert_eq!(s3_window(cpu), left);
    }
}

#[cfg(test)]
mod io_window_tests {
    use super::*;

    #[no_mangle]
    static mut g_joypad_buttons: u8 = 255;
    #[no_mangle]
    static mut g_joypad_dpad: u8 = 255;

    #[test]
    fn reserved_latches_preserve_inputs_and_audio_strobes() {
        let _guard = super::super::ppu::tile_tests::VIDEO.lock().unwrap();
        // SAFETY: VIDEO serializes audio strobes and all pad, IO and APU pointers stay in this scope.
        unsafe {
            let mut cpu: GBContext = core::mem::zeroed();
            let mut apu: super::super::audio::GBAudio = core::mem::zeroed();
            let mut io = [0u8; 129];
            let mut pad = GBJoypadState {
                dpad: 0xfe,
                buttons: 0xfd,
            };
            cpu.io = io.as_mut_ptr();
            cpu.joypad = (&raw mut pad).cast();
            cpu.config.model = GB_MODEL_DMG;
            cpu.apu = (&raw mut apu).cast();
            cpu.callbacks.on_audio_sample = Some(ink_sample);
            apu.nr52 = 0x80;
            apu.ch3.nr32 = 0x20;
            let ctx = &raw mut cpu;
            s3_cpu.owner = ctx;
            s3_cpu.span = 256;
            cpu.safe_ticks = 256;
            for select in [0, 16, 32, 48] {
                gbrt_timed_bus_write8(ctx, 0xff00, select, 11);
                assert_eq!(io[0], select);
                let pins = bus_read_joypad(ctx);
                assert_eq!(gbrt_timed_bus_read8(ctx, 0xff00, 11), pins);
            }
            assert_eq!(cpu.safe_ticks, 160);
            gbrt_timed_bus_write8(ctx, 0xff1c, 0x20, 11);
            assert_eq!(cpu.safe_ticks, 148);
            gbrt_timed_bus_write8(ctx, 0xff1c, 0x40, 11);
            assert_eq!(apu.ch3.nr32, 0x40);
            assert_eq!(apu.sample_timer, 119);
            s3_leave(ctx);
            gbrt_audio_sync(ctx);
            assert_eq!(cpu.cycles, 120);
            assert_eq!(apu.sample_timer, 120);
            assert!(!reserved_io(ctx));
        }
    }
}
