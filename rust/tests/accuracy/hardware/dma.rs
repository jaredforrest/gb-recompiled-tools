impl Pair {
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
                        println!(
                            "first DMA mismatch restart={restart:?} slot={n} reference={} actual={}",
                            reference.iter().filter(|&&b| b != 0).count(),
                            actual.iter().filter(|&&b| b != 0).count()
                        );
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
}
