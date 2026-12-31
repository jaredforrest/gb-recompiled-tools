// Exercise the public interpreter with a synthetic fixed-bank IRQ, a
// conditional return and a HRAM polling loop. No cartridge is required.
use super::*;

#[test]
fn idle_irq_matches_ordered_interrupt_and_poll() {
    let _guard = super::super::ppu::tile_tests::VIDEO.lock().unwrap();
    let mut rom = vec![0; 1 << 20];
    rom[0x147] = 0x13;
    rom[0x50..0x53].copy_from_slice(&[0xc3, 0x10, 2]);
    rom[0x210..0x216].copy_from_slice(&[0xf5, 0xf0, 0x93, 0xb7, 0x28, 4]);
    rom[0x21a..0x21c].copy_from_slice(&[0xf1, 0xd9]);
    rom[0x300..0x306].copy_from_slice(&[0x76, 0xf0, 0x8a, 0xa7, 0x20, 0xfa]);
    for dot in [1, 16, 57] {
        // SAFETY: The ROM and scratch state remain live for this synchronous run under the VIDEO lock.
        let mut run = |fast| unsafe {
            #[cfg(event_span)]
            if fast && dot == 1 {
                check_span_rounding();
            }
            let mut c: GBContext = core::mem::zeroed();
            let mut p: GBPPU = core::mem::zeroed();
            let mut io = [0; 129];
            let mut ram = [0; 8192];
            let mut hram = [0; 127];
            hram[10] = 0x39;
            c.config.model = GB_MODEL_DMG;
            c.rom = rom.as_mut_ptr();
            c.rom_size = rom.len() as _;
            c.mbc_type = 0x13;
            c.wram_bank = 1;
            c.wram = ram.as_mut_ptr();
            c.hram = hram.as_mut_ptr();
            c.io = io.as_mut_ptr();
            c.ppu = (&raw mut p).cast();
            setup_idle(&mut c, &mut p, dot);
            io[15] = 0xe4;
            io[128] = 4;
            io[0x40] = 0x91;
            if fast {
                assert!(!service_idle(&raw mut c, 0, 140));
                assert!(service_idle(&raw mut c, 0, 144));
            } else {
                ordered(&raw mut c);
            }
            assert_eq!(c.cycles, 144);
            (
                (
                    c.pc, c.sp, c.ime, c.halted, c.af.word, c.f_z, c.f_n, c.f_h, c.f_c,
                ),
                (
                    c.total_cycles,
                    c.frame_cycles,
                    c.div_counter,
                    c.last_sync_cycles,
                    p.mode_cycles,
                ),
                io,
                ram,
                hram,
            )
        };
        assert_eq!(run(true), run(false));
    }
}

unsafe fn ordered(c: *mut GBContext) {
    (*c).control.bytes.single_step_mode = 1;
    gb_handle_interrupts(c);
    for _ in 0..11 {
        (*c).control.bytes.stopped = 0;
        gb_interpret(c, (*c).pc);
    }
    assert_eq!((*c).halted, 1);
    gb_tick(c, 4);
}

#[cfg(event_span)]
// Called with the video test lock held and no active emulation.
unsafe fn check_span_rounding() {
    let mut c: GBContext = core::mem::zeroed();
    let mut io = [0u8; 129];
    c.io = io.as_mut_ptr();
    c.cycles = 12;
    c.last_sync_cycles = 12;
    io[IRQ_ENABLE] = 2;
    let mut p: GBPPU = core::mem::zeroed();
    p.mode = PPU_MODE_HBLANK;
    p.hblank_length = 204;
    p.lcdc = 0x91;
    p.stat = 8;
    for scx in 0..8 {
        p.scx = scx;
        for dot in 0..64 {
            p.mode_cycles = dot;
            let end = next_halt_deadline(&raw mut c, &p, 140, 0, 0).unwrap();
            assert_eq!(next_halt_deadline(&raw mut c, &p, 140, 0, end + 12), None);
            p.mode_cycles += 140;
            assert_eq!(Some(end - 140), halt_to_hblank(&raw mut c, &p));
        }
    }
    p.scanline = 143;
    assert_eq!(next_halt_deadline(&raw mut c, &p, 140, 0, 0), None);
    p.scanline = 1;
    p.stat |= 0x40;
    assert_eq!(next_halt_deadline(&raw mut c, &p, 140, 0, 0), None);
}

fn setup_idle(c: &mut GBContext, p: &mut GBPPU, dot: u32) {
    c.callbacks.on_audio_sample = Some(ink_sample);
    c.sp = 0xd000;
    c.pc = 0x301;
    c.ime = 1;
    c.halted = 1;
    c.af.word = 0x3920;
    c.f_h = 1;
    c.run_cycle_budget = 144;
    p.lcdc = 0x91;
    p.hblank_length = 204;
    p.mode = PPU_MODE_HBLANK;
    p.visible_mode = 0;
    p.mode_cycles = dot;
}
