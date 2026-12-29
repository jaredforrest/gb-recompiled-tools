use super::{Addr, Rom, State};

const SP: usize = 6;
const A: usize = 7;

impl State {
    pub(super) fn pair(&self, index: usize) -> Option<u16> {
        if index == SP {
            return self.regs[SP];
        }
        Some((self.regs[index]? << 8) | self.regs[index + 1]?)
    }

    fn set_pair(&mut self, index: usize, value: Option<u16>) {
        if index == SP {
            self.regs[SP] = value;
        } else {
            self.regs[index] = value.map(|v| v >> 8);
            self.regs[index + 1] = value.map(|v| v & 255);
        }
    }

    fn read_hl(&self, rom: &Rom) -> Option<u16> {
        let pc = self.pair(4)? as usize;
        let bank = self.mapper.bank(rom, pc)?;
        (pc < 0x8000).then(|| u16::from(rom.byte(bank, pc)))
    }

    fn mapper_store(&mut self, rom: &Rom, op: u8, imm: u16) {
        let a = self.regs[A];
        let hl = self.pair(4);
        let (addr, value) = match op {
            0xea => (Some(imm), a),
            0x02 => (self.pair(0), a),
            0x12 => (self.pair(2), a),
            0x22 | 0x32 | 0x77 => (hl, a),
            0x70..=0x75 => (hl, self.regs[(op & 7) as usize]),
            0x36 => (hl, Some(imm & 255)),
            _ => return,
        };
        if let Some(addr) = addr {
            self.mapper.write(rom, addr, value);
        }
    }

    fn adjust_hl(&mut self, rom: &Rom, op: u8) {
        if op & 8 != 0 {
            self.regs[A] = self.read_hl(rom);
            if self.regs[A].is_none() {
                self.set_pair(4, None);
                return;
            }
        }
        let step = if op & 16 == 0 { 1 } else { -1 };
        self.set_pair(4, self.pair(4).map(|v| v.wrapping_add_signed(step)));
    }

    fn register_op(&mut self, rom: &Rom, op: u8, imm: u16) {
        let dst = ((op >> 3) & 7) as usize;
        let src = (op & 7) as usize;
        let rr = dst & 6;
        match op {
            0x01 | 0x11 | 0x21 | 0x31 => self.set_pair(rr, Some(imm)),
            0x03 | 0x13 | 0x23 | 0x33 => {
                self.set_pair(rr, self.pair(rr).map(|n| n.wrapping_add(1)))
            }
            0x0b | 0x1b | 0x2b | 0x3b => {
                self.set_pair(rr, self.pair(rr).map(|n| n.wrapping_sub(1)))
            }
            0x09 | 0x19 | 0x29 | 0x39 => {
                let sum = self
                    .pair(4)
                    .zip(self.pair(rr))
                    .map(|(a, b)| a.wrapping_add(b));
                self.set_pair(4, sum);
            }
            0x22 | 0x32 | 0x2a | 0x3a => self.adjust_hl(rom, op),
            0x40..=0x7f if dst != SP => {
                self.regs[dst] = if src == 6 {
                    self.read_hl(rom)
                } else {
                    self.regs[src]
                };
            }
            0x36 => self.regs[A] = None,
            _ if op & 0xc7 == 6 => self.regs[dst] = Some(imm & 255),
            _ if matches!(op & 0xc7, 4 | 5) && dst != SP => self.regs[dst] = None,
            0x07 | 0x0a | 0x0f | 0x17 | 0x1a | 0x1f | 0x27 | 0x2f => self.regs[A] = None,
            _ => {}
        }
    }

    fn stack_op(&mut self, op: u8, imm: u16) {
        let adjusted = self.regs[SP].map(|v| v.wrapping_add_signed(imm as i8 as i16));
        match op {
            0xe8 => self.regs[SP] = adjusted,
            0xf8 => self.set_pair(4, adjusted),
            0xf9 => self.regs[SP] = self.pair(4),
            0xc1 | 0xd1 | 0xe1 => {
                self.set_pair(((op >> 3) & 6) as usize, None);
                self.regs[SP] = None;
            }
            0xf1 => {
                self.regs[A] = None;
                self.regs[SP] = None;
            }
            0xc0 | 0xc4 | 0xc5 | 0xc8 | 0xc9 | 0xcc | 0xcd | 0xd0 | 0xd4 | 0xd5 | 0xd8 | 0xd9
            | 0xdc | 0xe5 | 0xf5 => self.regs[SP] = None,
            _ if op & 0xc7 == 0xc7 => self.regs[SP] = None,
            _ => {}
        }
    }

    pub(super) fn execute(&mut self, rom: &Rom, (bank, pc): Addr, op: u8) {
        let imm = rom.word(bank, pc + 1) as u16;
        self.mapper_store(rom, op, imm);
        match op {
            0..=0x7f => self.register_op(rom, op, imm),
            0xaf => self.regs[A] = Some(0),
            0x80..=0xbf | 0xfa | 0xf0 | 0xf2 => self.regs[A] = None,
            0xcb if imm & 0xc0 != 0x40 && imm & 7 != 6 => self.regs[(imm & 7) as usize] = None,
            _ if op & 0xc7 == 0xc6 => self.regs[A] = None,
            _ => self.stack_op(op, imm),
        }
    }
}
