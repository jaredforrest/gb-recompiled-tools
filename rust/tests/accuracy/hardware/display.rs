impl Pair {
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
    unsafe fn display(&self, pixels: *const u32, mode: &str) {
        let control = mode.ends_with("control");
        let align = mode.starts_with("aligned");
        self.prepare_lcd(mode);
        let p = (*self.1).ppu.cast::<GBPPU>();
        let mut counts = [0usize; 3];
        let mut row_counts = [0usize; 2];
        let mut pixels_changed = [0usize; 2];
        for row in 1..=136 {
            let y = row + usize::from(align);
            let phase = (row - 1) % 68;
            let start = phase * 4;
            let port = if row <= 68 { 0x47 } else { 0x43 };
            self.observe_line(row, start, port, control, &mut counts);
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

    unsafe fn prepare_lcd(&self, mode: &str) {
        // Alternating nonuniform bitplanes expose fine scroll and palette changes.
        for i in 0..16 {
            self.write(0x8000 + i, if i & 1 == 0 { 0x55 } else { 0x33 });
        }
        for i in 0..1024 {
            self.write(0x9800 + i, 0);
        }
        for (a, v) in [(0xff47, 0xe4), (0xff42, 0), (0xff43, 0), (0xff40, 0x91)] {
            if mode.starts_with("guest") && a == 0xff40 {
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
        if mode.starts_with("aligned") {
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
    }

    unsafe fn observe_line(
        &self,
        row: usize,
        start: usize,
        port: u8,
        control: bool,
        counts: &mut [usize; 3],
    ) {
        let p = (*self.1).ppu.cast::<GBPPU>();
        let value = if port == 0x47 {
            if row % 2 == 0 {
                0xe4
            } else {
                0x1b
            }
        } else {
            (row % 8) as u8
        };
        let mut pos = 0;
        while pos < 456 {
            if pos == start {
                self.step(0xe0, if control { 0x90 } else { port }, value);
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
    }
}
