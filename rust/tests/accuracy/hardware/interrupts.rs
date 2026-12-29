impl Pair {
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
                let (sb, rust) = self.wait_timer_irq();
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

    unsafe fn wait_timer_irq(&self) -> (Option<usize>, Option<usize>) {
        let c = self.1;
        let r = GB_get_registers(self.0);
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
        (sb, rust)
    }
}
