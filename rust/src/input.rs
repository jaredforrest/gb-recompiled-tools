//! InkBoy GP1 packets and physical button debounce.
const WIRE: [u8; 8] = [64, 32, 16, 128, 8, 2, 4, 1];
#[cfg(any(test, target_arch = "xtensa"))]
fn encode_mask(mask: u8) -> u8 {
    let mut out = 0;
    for (i, x) in WIRE.iter().enumerate() {
        if mask & (1 << i) != 0 {
            out |= *x;
        }
    }
    out
}
#[no_mangle]
pub extern "C" fn map_keys(raw: u8) -> u8 {
    let mut mask = 0;
    for (i, x) in WIRE.iter().enumerate() {
        if raw & x != 0 {
            mask |= 1 << i;
        }
    }
    mask
}

fn crc(seq: u16, mask: u8) -> u8 {
    let mut v = 0u8;
    for b in [1, (seq >> 8) as u8, seq as u8, mask] {
        v ^= b;
        for _ in 0..8 {
            v = (v << 1) ^ if v & 128 != 0 { 7 } else { 0 };
        }
    }
    v
}
pub fn packet(seq: u16, mask: u8) -> [u8; 15] {
    let mut out = *b"GP1:0000:00:00\n";
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for (j, b) in [
        (4, (seq >> 8) as u8),
        (6, seq as u8),
        (9, mask),
        (12, crc(seq, mask)),
    ] {
        out[j] = HEX[(b >> 4) as usize];
        out[j + 1] = HEX[(b & 15) as usize];
    }
    out
}
fn digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
fn decode(b: &[u8; 15]) -> Option<(u16, u8)> {
    if &b[..4] != b"GP1:" || b[8] != 58 || b[11] != 58 || b[14] != 10 {
        return None;
    }
    let pair = |i: usize| Some((digit(b[i])? << 4) | digit(b[i + 1])?);
    let seq = u16::from_be_bytes([pair(4)?, pair(6)?]);
    let mask = pair(9)?;
    (crc(seq, mask) == pair(12)?).then_some((seq, mask))
}
#[derive(Default)]
pub struct Parser {
    line: [u8; 15],
    used: usize,
    last: Option<u16>,
}
impl Parser {
    pub fn push(&mut self, b: u8) -> Option<u8> {
        if b != 10 {
            if self.used < 15 {
                self.line[self.used] = b;
                self.used += 1;
            }
            return None;
        }
        let n = core::mem::take(&mut self.used);
        if n != 14 {
            return None;
        }
        self.line[14] = 10;
        let (seq, mask) = decode(&self.line)?;
        if let Some(last) = self.last {
            if !(1..0x8000).contains(&seq.wrapping_sub(last)) {
                return None;
            }
        }
        self.last = Some(seq);
        Some(mask)
    }
}
#[derive(Default)]
#[repr(C)]
pub struct Button {
    raw: bool,
    pub(crate) stable: bool,
    handled: bool,
    change: i64,
    press: i64,
}
pub enum BoardKey {
    Boot,
    Power,
}
pub enum PressMode {
    Live,
    LongPress,
}
pub fn board_event(b: &mut Button, down: bool, key: BoardKey, mode: PressMode, t: i64) -> i32 {
    let power = matches!(key, BoardKey::Power);
    if b.raw != down {
        b.raw = down;
        b.change = t;
    }
    if b.stable != down && t - b.change >= 30000 {
        b.stable = down;
        if down {
            b.press = t;
            b.handled = false;
        } else if !b.handled {
            return if power { 256 } else { 1024 };
        }
    }
    if !b.stable || b.handled || (matches!(mode, PressMode::LongPress) && t - b.press < 700000) {
        return 0;
    }
    b.handled = true;
    if power {
        2048
    } else {
        512
    }
}

// The scripted replay resets the receiver before each report.
// Only the emulator task owns this table, initialized before playback.
#[cfg(target_arch = "xtensa")]
mod scripted {
    use super::{decode, encode_mask, packet};
    static mut PACKETS: [[u8; 15]; 256] = [[0; 15]; 256];
    extern "C" {
        fn report_key(raw: u8);
    }
    #[no_mangle]
    pub unsafe extern "C" fn prepare_packets() {
        for i in 0..256 {
            PACKETS[i] = packet(i as u16, encode_mask(i as u8));
        }
    }
    #[no_mangle]
    pub unsafe extern "C" fn inject(k: u32) {
        if let Some((_, raw)) = decode(&PACKETS[k as u8 as usize]) {
            report_key(raw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_masks() {
        for i in 0..=255 {
            let m = encode_mask(i);
            assert_eq!(map_keys(m), i);
            let mut p = Parser::default();
            let msg = packet(65535, m);
            assert_eq!(msg.into_iter().find_map(|b| p.push(b)), Some(m));
            assert_eq!(msg.into_iter().find_map(|b| p.push(b)), None);
            assert_eq!(packet(0, m).into_iter().find_map(|b| p.push(b)), Some(m));
            for j in 0..15 {
                let mut bad = msg;
                bad[j] ^= 1;
                assert_eq!(decode(&bad), None);
            }
        }
    }
    #[test]
    fn debounce() {
        let mut b = Button::default();
        assert_eq!(board_event(&mut b, true, BoardKey::Boot, PressMode::LongPress, 0), 0);
        assert_eq!(board_event(&mut b, true, BoardKey::Boot, PressMode::LongPress, 30000), 0);
        assert_eq!(board_event(&mut b, true, BoardKey::Boot, PressMode::LongPress, 730000), 512);
        assert_eq!(board_event(&mut b, true, BoardKey::Boot, PressMode::LongPress, 731000), 0);
    }
    #[test]
    fn live_power_triggers_once_per_press() {
        let mut b = Button::default();
        let mut event = |down, t| board_event(&mut b, down, BoardKey::Power, PressMode::Live, t);
        assert_eq!(event(true, 0), 0);
        assert_eq!(event(true, 29999), 0);
        assert_eq!(event(true, 30000), 2048);
        assert_eq!(event(false, 31000), 0);
        assert_eq!(event(false, 61000), 0);
    }
}
