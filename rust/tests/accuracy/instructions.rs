struct Stream(u64);
impl Stream {
    fn next(&mut self) -> u16 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x as u16
    }
    fn instruction(&mut self, hl: u16, sp: u16) -> [u8; 3] {
        let op = self.next() as u8;
        let mem = (0xc000..0xe000).contains(&hl);
        let force_prefix = self.next() & 7 == 0;
        let operand = self.next();
        if force_prefix || op == 0xcb {
            let sub = operand as u8;
            return [0xcb, if !mem && sub & 7 == 6 { sub ^ 1 } else { sub }, 0];
        }
        Self::base_instruction(op, operand, mem, sp)
    }

    fn base_instruction(op: u8, operand: u16, mem: bool, sp: u16) -> [u8; 3] {
        let addr = 0xc000 | (operand & 8191);
        match op {
            0x40..=0xbf if op != 0x76 && (mem || op & 7 != 6 && op >> 3 & 7 != 6) => {}
            0x22 | 0x2a | 0x32 | 0x3a | 0x34..=0x36 if mem => {}
            0x00
            | 0x04..=0x07
            | 0x09
            | 0x0c..=0x0f
            | 0x14..=0x17
            | 0x19
            | 0x1c..=0x1f
            | 0x23..=0x27
            | 0x29
            | 0x2b..=0x2f
            | 0x37
            | 0x39
            | 0x3c..=0x3f
            | 0xc6
            | 0xce
            | 0xd6
            | 0xde
            | 0xe6
            | 0xee
            | 0xf6
            | 0xfe
            | 0xf8 => {}
            0xc5 | 0xd5 | 0xe5 | 0xf5 if sp >= 0xc002 => {}
            0xc1 | 0xd1 | 0xe1 | 0xf1 if sp <= 0xdffe => {}
            0xe8 if (0xc000..0xe000).contains(&sp.wrapping_add_signed(operand as i8 as i16)) => {}
            0xea | 0xfa => return [op, addr as u8, (addr >> 8) as u8],
            _ => return Self::fallback(operand, mem, addr),
        }
        [op, operand as u8, (operand >> 8) as u8]
    }

    fn fallback(operand: u16, mem: bool, addr: u16) -> [u8; 3] {
        if operand & 3 == 0 {
            return [0x21, addr as u8, (addr >> 8) as u8];
        }
        if operand & 3 == 1 {
            return [
                0xcb,
                ((operand >> 8) as u8 & 0xf8) | if mem { 6 } else { 7 },
                0,
            ];
        }
        let op = 0x80 | ((operand >> 8) as u8 & 0x38) | 7;

        [op, operand as u8, (operand >> 8) as u8]
    }

    unsafe fn sequence_step(&mut self, case: usize, step: usize, cpu: &GBContext) -> [u8; 3] {
        // Reset and configure the timer through real instructions on both machines.
        match step {
            0 => [0x3e, 0, 0],
            1 => [0xe0, 7, 0],
            2 => [0xe0, 4, 0],
            3 => [0x3e, self.next() as u8, 0],
            4 => [0xe0, 5, 0],
            5 => [0x3e, self.next() as u8, 0],
            6 => [0xe0, 6, 0],
            7 => [0x3e, 4 + (case % 4) as u8, 0],
            8 => [0xe0, 7, 0],
            _ if step % 8 == 6 => [0xf0, 4, 0],
            _ if step % 8 == 7 => [0xf0, 5, 0],
            // Keep targets inside ROM0 so neither model needs a mapper.
            _ if step % 13 == 0 => {
                let cond = usize::from(self.next() % 5);
                let offset = (self.next() & 31) as u8;
                if self.next() & 1 == 0 {
                    [[0x18, 0x20, 0x28, 0x30, 0x38][cond], offset, 0]
                } else {
                    let [lo, hi] = (cpu.pc + 3 + u16::from(offset)).to_le_bytes();
                    [[0xc3, 0xc2, 0xca, 0xd2, 0xda][cond], lo, hi]
                }
            }
            _ => self.instruction(cpu.hl.word, cpu.sp),
        }
    }
}
