use super::{PAGE, Rom, State};

// Detect MBC1 multicarts by their second cartridge header.
const LOGO: [u8; 48] = [
    0xce, 0xed, 0x66, 0x66, 0xcc, 0x0d, 0, 0x0b, 3, 0x73, 0, 0x83, 0, 0x0c, 0, 0x0d, 0, 8, 0x11,
    0x1f, 0x88, 0x89, 0, 0x0e, 0xdc, 0xcc, 0x6e, 0xe6, 0xdd, 0xdd, 0xd9, 0x99, 0xbb, 0xbb, 0x67,
    0x63, 0x6e, 0x0e, 0xec, 0xcc, 0xdd, 0xdc, 0x99, 0x9f, 0xbb, 0xb9, 0x33, 0x3e,
];

impl<'a> Rom<'a> {
    pub(super) fn new(data: &'a [u8]) -> Self {
        let banks = match data[0x148] {
            n @ 0..=8 => 2 << n,
            0x52 => 72,
            0x53 => 80,
            0x54 => 96,
            _ => 0,
        };
        let offset = 16 * PAGE + 0x104;
        let multi = banks > 16 && data.get(offset..offset + 48) == Some(&LOGO);
        Self {
            banks,
            data,
            mbc: data[0x147],
            shift: if multi { 4 } else { 5 },
        }
    }

    pub(super) fn seed(&self, bank: Option<usize>) -> State {
        let mut m = Mapper {
            generic: bank.map(|b| b as u16),
            ..Mapper::default()
        };
        match self.mbc {
            1..=3 => {
                m.low = m.generic.map(|n| (n & 31).max(1));
                m.high = Some((m.generic.unwrap_or_default() >> 5) & 3);
                m.mode = Some(0);
            }
            0x0f..=0x13 => m.low = m.generic.map(|n| (n & 127).max(1)),
            0x19..=0x1e => {
                m.low = m.generic.map(|n| n & 255);
                m.high = Some((m.generic.unwrap_or_default() >> 8) & 1);
            }
            _ => {}
        }
        State {
            mapper: m,
            ..State::default()
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Mapper {
    low: Option<u16>,
    high: Option<u16>,
    mode: Option<u16>,
    generic: Option<u16>,
}

impl Mapper {
    pub(super) fn join(&mut self, other: Self) {
        if self.low != other.low {
            self.low = None;
        }
        if self.high != other.high {
            self.high = None;
        }
        if self.mode != other.mode {
            self.mode = None;
        }
        if self.generic != other.generic {
            self.generic = None;
        }
    }

    fn mbc1(&self, rom: &Rom, lower: bool) -> Option<usize> {
        let high = (self.high? as usize) << rom.shift;
        if lower {
            return if self.mode? == 0 {
                Some(0)
            } else {
                high.checked_rem(rom.banks)
            };
        }
        let low = self.low?.max(1) as usize;
        (high | (low & ((1 << rom.shift) - 1))).checked_rem(rom.banks)
    }

    pub(super) fn bank(&self, rom: &Rom, pc: usize) -> Option<usize> {
        let raw = match rom.mbc {
            _ if pc < PAGE && !(1..=3).contains(&rom.mbc) => return Some(0),
            0 => return Some(usize::from(rom.banks > 1)),
            1..=3 => return self.mbc1(rom, pc < PAGE),
            0x0f..=0x13 => self.low?.max(1) as usize,
            0x19..=0x1e => usize::from((self.high? << 8) | self.low?),
            _ => return self.generic.map(usize::from),
        };
        raw.checked_rem(rom.banks)
    }

    pub(super) fn write(&mut self, rom: &Rom, addr: u16, value: Option<u16>) {
        let mask = |n| value.map(|v| v & n);
        match (rom.mbc, addr) {
            (1..=3, 0x2000..=0x3fff) => self.low = mask(31),
            (1..=3, 0x4000..=0x5fff) => self.high = mask(3),
            (1..=3, 0x6000..=0x7fff) => self.mode = mask(1),
            (0x0f..=0x13, 0x2000..=0x3fff) => self.low = mask(127),
            (0x19..=0x1e, 0x2000..=0x2fff) => self.low = mask(255),
            (0x19..=0x1e, 0x3000..=0x3fff) => self.high = mask(1),
            (_, 0x2000..=0x3fff) => {
                self.generic = mask(31).and_then(|v| v.max(1).checked_rem(rom.banks as u16))
            }
            _ => {}
        }
    }
}
