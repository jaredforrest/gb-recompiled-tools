// One process per probe. The emulation core and the PPU cache are single-owner.
extern "C" {
    fn GB_set_rgb_encode_callback(g: Machine, cb: unsafe extern "C" fn(Machine, u8, u8, u8) -> u32);
    fn GB_run_frame(g: Machine) -> u64;
}
unsafe extern "C" fn shade(_: Machine, r: u8, _: u8, _: u8) -> u32 {
    3 - u32::from(r) / 85
}
unsafe fn storage(g: Machine, index: i32, min: usize) -> *mut u8 {
    let mut size = 0;
    let p = GB_get_direct_access(g, index, &mut size, core::ptr::null_mut());
    assert!(!p.is_null() && size >= min);
    p
}
pub unsafe fn hardware() {
    let mode = std::env::args().nth(1).unwrap();
    let rom = if mode == "rom" {
        std::fs::read(std::env::args().nth(2).unwrap()).unwrap()
    } else {
        vec![0; 32768]
    };
    let allocation = GB_alloc();
    assert!(!allocation.is_null());
    let g = GB_init(allocation, 2);
    assert!(!g.is_null());
    let mut pixels = vec![u32::MAX; 256 * 224];
    GB_set_pixels_output(g, pixels.as_mut_ptr());
    GB_set_rgb_encode_callback(g, shade);
    GB_set_turbo_mode(g, true, false);
    GB_load_rom_from_buffer(g, rom.as_ptr(), rom.len());
    GB_write_memory(g, 0xff50, 1);
    GB_write_memory(g, 0xffff, 0);
    GB_write_memory(g, 0xff40, 0);
    *GB_get_registers(g) = [0x01b0, 0x13, 0xd8, 0x14d, 0xfffe, 0x100];
    if mode == "rom" {
        // Test cartridges set up their own devices. Supply ordinary DMG entry registers.
        for (addr, v) in [
            (0xff26, 0x80),
            (0xff24, 0x77),
            (0xff25, 0xf3),
            (0xff47, 0xfc),
            (0xff40, 0x91),
        ] {
            GB_write_memory(g, addr, v);
        }
        let ram = storage(g, 2, 8192);
        for _ in 0..12000 {
            GB_run_frame(g);
            if ram_result(ram, 8192).is_some() {
                break;
            }
        }
    } else {
        let ctx = gb_context_create(cartridge::cart_default_config());
        assert!(!ctx.is_null() && gb_context_load_rom(ctx, rom.as_ptr(), rom.len()));
        gb_context_reset(ctx, true);
        let mut strips: [[crate::ppu::Strip; 12]; 12] = core::mem::zeroed();
        for (i, block) in strips.iter_mut().enumerate() {
            crate::ppu::strip_mem[i] = block.as_mut_ptr().cast();
        }
        crate::ppu::track_video(ctx.cast());
        gb_write8(ctx, 0xff40, 0);
        let pair = Pair(g, ctx);
        pair.write(0xff0f, 0);
        pair.write(0xff04, 0);
        match mode.as_str() {
            "reads" => pair.reads(),
            "dma" => pair.dma(),
            "irq" => pair.interrupts(),
            "timer" => pair.timer_irq(),
            "ppu" | "control" | "aligned" | "aligned-control" | "guest" | "guest-control" => pair
                .display(
                    pixels.as_mut_ptr(),
                    mode.ends_with("control"),
                    mode.starts_with("aligned"),
                    mode.starts_with("guest"),
                ),
            "bus" => pair.dma_bus(),
            "apu" => pair.audio(),
            _ => panic!("unknown mode"),
        }
        gb_context_destroy(ctx);
        crate::ppu::strip_mem = [core::ptr::null_mut(); 12];
    }
    GB_free(g);
    GB_dealloc(g);
}
struct Pair(Machine, *mut GBContext);
impl Pair {
    unsafe fn write(&self, addr: u16, value: u8) {
        GB_write_memory(self.0, addr, value);
        gb_write8(self.1, addr, value);
    }
    unsafe fn read(&self, addr: u16) -> (u8, u8) {
        (GB_read_memory(self.0, addr), gb_read8(self.1, addr))
    }
    // Use real instructions in HRAM so DMA cannot block instruction fetch.
    unsafe fn step(&self, op: u8, arg: u8, a: u8) {
        let c = self.1;
        let r = GB_get_registers(self.0);
        (*r)[5] = 0xff80;
        (*c).pc = 0xff80;
        (*r)[0] = u16::from(a) << 8;
        (*c).af.word = (*r)[0];
        (*c).unpack_flags();
        self.write(0xff80, op);
        self.write(0xff81, arg);
        let reference = GB_run(self.0);
        let cycles = gb_debug_step(c, GB_EXECUTION_INTERPRETER);
        assert_eq!(cycles * 2, reference, "opcode {op:x}");
        assert_eq!((*c).pc, (*r)[5], "instruction boundary");
        gb_sync(c);
    }
    unsafe fn idle(&self, n: usize) {
        for _ in 0..n {
            self.step(0, 0, 0);
        }
    }
    unsafe fn dma(&self) {
        let oam = storage(self.0, 7, 160);
        let mut rng = Stream(827364);
        let mut checked = 0;
        let mut different = 0;
        for restart in [
            None,
            Some(0),
            Some(1),
            Some(40),
            Some(80),
            Some(156),
            Some(159),
        ] {
            for i in 0..512 {
                self.write(0xc000 + i, rng.next() as u8);
            }
            for i in 0..160 {
                self.write(0xfe00 + i, 0);
            }
            self.step(0xe0, 0x46, 0xc0);
            for n in 0..326 {
                if restart == Some(n) {
                    self.step(0xe0, 0x46, 0xc1);
                } else {
                    self.idle(1);
                }
                let reference = core::slice::from_raw_parts(oam, 160);
                let actual = core::slice::from_raw_parts((*self.1).oam, 160);
                if reference != actual {
                    if different == 0 {
                        println!("first DMA mismatch restart={restart:?} slot={n} reference={} actual={}",reference.iter().filter(|&&b|b!=0).count(),actual.iter().filter(|&&b|b!=0).count());
                    }
                    different += 1;
                }
                checked += 1;
            }
            assert_eq!(
                core::slice::from_raw_parts(oam, 160),
                core::slice::from_raw_parts((*self.1).oam, 160)
            );
            let offset = if restart.is_some() { 256 } else { 0 };
            assert_eq!(
                core::slice::from_raw_parts((*self.1).oam, 160),
                core::slice::from_raw_parts((*self.1).wram.add(offset), 160)
            );
        }
        println!("DMA completed=7 snapshots={checked} different={different}");
    }
    unsafe fn dma_bus(&self) {
        // A CPU-visible bus conflict is a stronger criterion than a raw storage snapshot.
        for addr in [0xc123, 0xfe00] {
            let mut mismatch = 0;
            let mut checked = 0;
            for delay in 0..=164 {
                for i in 0..160 {
                    self.write(0xc000 + i, (i as u8).wrapping_add(17));
                    self.write(0xfe00 + i, 0);
                }
                self.write(0xc123, 0xe3);
                self.step(0xe0, 0x46, 0xc0);
                self.idle(delay);
                (*GB_get_registers(self.0))[3] = addr;
                (*self.1).hl.word = addr;
                self.step(0x7e, 0, 0);
                let a = ((*GB_get_registers(self.0))[0] >> 8) as u8;
                let b = (*self.1).af.bytes().a;
                if a != b {
                    if mismatch < 3 {
                        println!("addr={addr:04x} delay={delay} ref={a:02x} actual={b:02x}");
                    }
                    mismatch += 1;
                }
                checked += 1;
                self.idle(166 - delay);
            }
            println!("BUS addr={addr:04x} samples={checked} different={mismatch}");
        }
    }
    unsafe fn interrupts(&self) {
        let c = self.1;
        let r = GB_get_registers(self.0);
        let mut checked = 0;
        for ie in 1..32u8 {
            for flags in 1..32u8 {
                let pending = ie & flags;
                if pending == 0 {
                    continue;
                }
                self.write(0xffff, 0);
                self.write(0xff0f, 0);
                self.step(0xfb, 0, 0);
                self.idle(1);
                (*c).sp = 0xd002;
                (*r)[4] = 0xd002;
                let pc = 0x4000 + checked as u16;
                (*c).pc = pc;
                (*r)[5] = pc;
                self.write(0xffff, ie);
                self.write(0xff0f, flags);
                let start = (*c).cycles;
                gb_handle_interrupts(c);
                let elapsed = GB_run(self.0);
                assert_eq!((elapsed, (*c).cycles - start), (40, 20));
                let vector = 0x40 + pending.trailing_zeros() as u16 * 8;
                assert_eq!(((*r)[5], (*c).pc), (vector, vector));
                assert_eq!(((*r)[4], (*c).sp), (0xd000, 0xd000));
                let remaining = 0xe0 | flags & !(1 << pending.trailing_zeros());
                assert_eq!(self.read(0xff0f), (remaining, remaining));
                for (i, b) in pc.to_le_bytes().into_iter().enumerate() {
                    assert_eq!(self.read(0xd000 + i as u16), (b, b));
                }
                checked += 1;
            }
        }
        println!("IRQ masks={checked} different=0");
    }
    unsafe fn timer_irq(&self) {
        let c = self.1;
        let r = GB_get_registers(self.0);
        let mut mismatches = 0;
        self.write(0xff90, 0);
        for rate in 0..4 {
            for delay in 0..64 {
                self.write(0xffff, 0);
                self.write(0xff07, 0);
                self.write(0xff04, 0);
                self.idle(delay);
                self.write(0xff05, 0xff);
                self.write(0xff06, 0x42);
                self.write(0xff0f, 0);
                self.step(0xfb, 0, 0);
                self.idle(1);
                (*c).sp = 0xd002;
                (*r)[4] = 0xd002;
                self.write(0xffff, 4);
                self.step(0xe0, 7, 4 + rate);
                let mut rust = None;
                let mut sb = None;
                for slot in 0..270 {
                    if rust.is_none() {
                        (*c).pc = 0xff90;
                        let start = (*c).cycles;
                        gb_handle_interrupts(c);
                        if (*c).pc == 0x50 {
                            assert_eq!((*c).cycles - start, 20);
                            rust = Some(slot);
                        } else {
                            assert_eq!(gb_debug_step(c, GB_EXECUTION_INTERPRETER), 4);
                        }
                    }
                    if sb.is_none() {
                        (*r)[5] = 0xff90;
                        let ticks = GB_run(self.0);
                        if (*r)[5] == 0x50 {
                            assert_eq!(ticks, 40);
                            sb = Some(slot);
                        } else {
                            assert_eq!(ticks, 8);
                        }
                    }
                    if sb.is_some() && rust.is_some() {
                        break;
                    }
                }
                assert!(sb.is_some() && rust.is_some());
                if sb != rust {
                    if mismatches < 4 {
                        println!("TAC={rate} delay={delay} reference={sb:?} actual={rust:?}");
                    }
                    mismatches += 1;
                }
            }
        }
        println!("TIMER cases=256 different={mismatches}");
    }
    // A direct debugger peek and a CPU read need not sample the same dot.
    // Move a real LDH read one M-cycle later on each two-line interval.
    unsafe fn reads(&self) {
        self.step(0xe0, 0x40, 0x91);
        for y in [144, 0, 1] {
            let mut steps = 0;
            while self.read(0xff44).0 != y {
                self.idle(1);
                steps += 1;
                assert!(steps < 18000);
            }
        }
        for fine in 0..8 {
            self.write(0xff43, fine);
            for port in [0x44, 0x41] {
                // With 114 pairs of lines per pass, use a whole number of frames
                // to keep the phase and VBlank placement fixed across all SCX values.

                let mut diff = 0;
                for delay in 0..114 {
                    self.idle(delay);
                    self.step(0xf0, port, 0);
                    let a = ((*GB_get_registers(self.0))[0] >> 8) as u8;
                    let b = (*self.1).af.bytes().a;
                    if a != b {
                        println!("port={port:x} delay={} ref={a} actual={b}", delay * 4);
                        diff += 1;
                    }
                    self.idle(114 * 2 - delay - 3);
                }
                println!("READ fine={fine} port={port:x} samples=114 different={diff}");
                self.idle(114 * (308 - 228));
            }
        }
    }
    unsafe fn display(&self, pixels: *const u32, control: bool, align: bool, guest: bool) {
        // Alternating nonuniform bitplanes expose fine scroll and palette changes.
        for i in 0..16 {
            self.write(0x8000 + i, if i & 1 == 0 { 0x55 } else { 0x33 });
        }
        for i in 0..1024 {
            self.write(0x9800 + i, 0);
        }
        for (a, v) in [(0xff47, 0xe4), (0xff42, 0), (0xff43, 0), (0xff40, 0x91)] {
            if guest && a == 0xff40 {
                self.step(0xe0, 0x40, v);
            } else {
                self.write(a, v);
            }
        }
        // Discard the first frame after LCD enable. Align by observed LY rather than boot ROM duration.
        for y in [144, 0, 1] {
            let mut n = 0;
            while self.read(0xff44).0 != y {
                self.idle(1);
                n += 1;
                assert!(n < 18000);
            }
            println!("line {y} rust={} slots={n}", self.read(0xff44).1);
        }
        let p = (*self.1).ppu.cast::<GBPPU>();
        if align {
            // Once only, align the start of the next mode 3 using the public STAT register.
            // Advance each machine independently through that edge then finish the line.
            let mut a = 0;
            while GB_read_memory(self.0, 0xff41) & 3 != 3 {
                (*GB_get_registers(self.0))[5] = 0xff80;
                assert_eq!(GB_run(self.0), 8);
                a += 4;
                assert!(a < 128);
            }
            let mut b = 0;
            while gb_read8(self.1, 0xff41) & 3 != 3 {
                (*self.1).pc = 0xff80;
                assert_eq!(gb_debug_step(self.1, GB_EXECUTION_INTERPRETER), 4);
                gb_sync(self.1);
                b += 4;
                assert!(b < 128);
            }
            println!("STAT edge reference={a} rust={b}");
            self.idle((456 - 80) / 4);
        }
        let mut counts = [0usize; 3];
        let mut row_counts = [0usize; 2];
        let mut pixels_changed = [0usize; 2];
        for row in 1..=136 {
            let y = row + usize::from(align);
            let mut pos = 0;
            let phase = (row - 1) % 68;
            let start = phase * 4;
            let port = if row <= 68 { 0x47 } else { 0x43 };
            while pos < 456 {
                if pos == start {
                    self.step(
                        0xe0,
                        if control { 0x90 } else { port },
                        if port == 0x47 {
                            if row % 2 == 0 {
                                0xe4
                            } else {
                                0x1b
                            }
                        } else {
                            (row % 8) as u8
                        },
                    );
                    pos += 12;
                } else {
                    self.idle(1);
                    pos += 4;
                }
                let (a, b) = self.read(0xff44);
                if a != b && row == 1 {
                    println!(
                        "LY ref={a} actual={b} pos={pos} mode_cycles={}",
                        (*p).mode_cycles
                    );
                }
                counts[0] += usize::from(a != b);
                let (a, b) = self.read(0xff41);
                counts[1] += usize::from((a ^ b) & 7 != 0);
                counts[2] += 1;
            }
            let mut mismatch = 0;
            for x in 0..160 {
                let i = 160 * y + x;
                let shade = *pixels.add(i);
                assert!(shade <= 3);
                mismatch += usize::from(shade != u32::from((*p).framebuffer[i]));
            }
            let index = usize::from(row > 68);
            row_counts[index] += usize::from(mismatch != 0);
            pixels_changed[index] += mismatch;
            println!("row={y} port={port:02x} start={start} pixels_different={mismatch}");
        }
        for (i, port) in ["BGP", "SCX"].iter().enumerate() {
            println!(
                "{port} rows=68 mismatching_rows={} different={}",
                row_counts[i], pixels_changed[i]
            );
        }
        println!(
            "PPU samples={} LY_different={} STAT_different={}",
            counts[2], counts[0], counts[1]
        );
    }
    unsafe fn audio(&self) {
        // Known nonzero wave data distinguishes power-off clearing from startup differences.
        self.write(0xff26, 0);
        self.write(0xff26, 0x80);
        self.write(0xff1a, 0);
        for i in 0..16u8 {
            let value = 0x37 + i;
            self.step(0xe0, 0x30 + i, value);
            assert_eq!(self.read(0xff30 + u16::from(i)), (value, value));
        }
        self.step(0xe0, 0x26, 0);
        let mut lost = 0;
        for i in 0..16u8 {
            let (a, b) = self.read(0xff30 + u16::from(i));
            assert_eq!(a, 0x37 + i);
            if a != b {
                lost += 1;
            }
        }
        println!("WAVE bytes=16 different={lost}");
        for channel in 0..4 {
            let mut different = 0;
            let mut checked = 0;
            let mut active = 0;
            for phase in 0..16 {
                self.write(0xff26, 0);
                self.write(0xff04, 0);
                self.write(0xff26, 0x80);
                self.idle(phase * 128);
                let base = [0x11, 0x16, 0x1b, 0x20][channel];
                if channel == 2 {
                    self.step(0xe0, 0x1a, 128);
                }
                self.step(0xe0, base, 255);
                self.step(0xe0, base + 1, if channel == 2 { 0x20 } else { 0xf0 });
                self.step(0xe0, base + 3, 0xc0);
                for slot in 0..257 {
                    let (a, b) = self.read(0xff26);
                    active += usize::from(a & (1 << channel) != 0);
                    if (a ^ b) & (1 << channel) != 0 {
                        if different == 0 {
                            println!("channel={} first mismatch phase={phase} slot={slot} ref={a:02x} actual={b:02x}",channel+1);
                        }
                        different += 1;
                    }
                    checked += 1;
                    self.idle(16);
                }
            }
            assert!(active > 0 && active < checked);
            println!(
                "APU channel={} samples={checked} different={different}",
                channel + 1
            );
        }
    }
}
