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
                        check_dot(&mut cpu, &mut ppu, line, draw, dot);
                    }
                }
            }
            ppu.mode = PPU_MODE_DRAW;
            ppu.mode_cycles = 13;
            cpu.run_cycle_budget = 24;
            assert_eq!(s3_window(&mut cpu), 24);
            io[128] = 2;
            assert_eq!(s3_window(&mut cpu), 0);
            io[128] = 0;
            cpu.dma.pending = 1;
            assert_eq!(s3_window(&mut cpu), 0);
        }
    }
    unsafe fn check_dot(cpu: &mut GBContext, ppu: &mut GBPPU, line: u8, draw: u16, dot: u32) {
        let blank = 80 + u32::from(draw);
        (ppu.mode, ppu.mode_cycles) = if dot < 80 {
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
