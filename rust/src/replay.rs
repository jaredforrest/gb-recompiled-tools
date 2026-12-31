//! Replay scheduling in DMG dot clocks. No floating point or allocation.
const DOTS: u64 = 1 << 22;
const MICROS: u64 = 1_000_000;

#[repr(C)]
pub struct Row {
    pub count: u16,
    pub mask: u8,
    pub period: u8,
}
impl Row {
    pub fn keys(&self, index: u16) -> u8 {
        let period = u16::from(self.period);
        if period == 0 || index % period < period / 2 {
            self.mask
        } else {
            0
        }
    }
}
/// Count all replay steps at compile time for the board trace and sampling buffers.
pub const fn slice_count(rows: &[Row]) -> usize {
    let mut count = 0usize;
    let mut i = 0;
    while i < rows.len() {
        count = match count.checked_add(rows[i].count as usize) {
            Some(n) => n,
            None => panic!("replay route exceeds addressable step count"),
        };
        i += 1;
    }
    count
}

pub struct Pacer {
    deadline: i64,
    remainder: u32,
}
impl Pacer {
    pub fn new(now: i64) -> Self {
        Self {
            deadline: now,
            remainder: 0,
        }
    }
    pub fn advance(&mut self, dots: u32) -> i64 {
        let total = u64::from(dots) * MICROS + u64::from(self.remainder);
        self.remainder = (total % DOTS) as u32;
        self.deadline += (total / DOTS) as i64;
        self.deadline
    }
    pub fn rebase(&mut self, now: i64) {
        self.deadline = now - 25000;
    }
}
#[repr(C)]
#[derive(Default)]
pub struct Stats {
    pub cycles: u64,
    pub step: u64,
    pub halt: u64,
    pub interpreted: u64,
    pub elapsed: i64,
    pub paused: i64,
    pub frames: u32,
    pub late: u32,
    pub peak: u32,
}
impl Stats {
    pub fn record(&mut self, dots: u32, cost: u32, frame: bool) {
        self.cycles += u64::from(dots);
        self.frames += u32::from(frame);
        self.peak = self.peak.max(cost);
        self.late += u32::from(u64::from(cost) * DOTS > u64::from(dots) * MICROS);
    }
}
#[repr(C)]
pub struct Slice {
    pub guest: u32,
    pub cost: u32,
    pub pack: u32,
    pub gap: u32,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_length_counts_steps_across_rows() {
        const MAX: Row = Row {
            count: u16::MAX,
            mask: 2,
            period: 1,
        };
        const TOTAL: usize = slice_count(&[MAX, MAX]);
        assert_eq!(TOTAL, 131070);
        assert_eq!(slice_count(&[]), 0);
    }
    #[test]
    fn paced_second() {
        let mut p = Pacer::new(17);
        for _ in 0..65536 {
            p.advance(64);
        }
        assert_eq!(p.deadline, 1000017);
        p.rebase(4000000);
        assert_eq!(p.advance(0), 3975000);
    }
    #[test]
    fn pulses_and_cutoff() {
        let row = Row {
            count: 6,
            mask: 8,
            period: 3,
        };
        assert_eq!(
            (0..row.count).map(|i| row.keys(i)).collect::<Vec<_>>(),
            [8, 0, 0, 8, 0, 0]
        );
        let mut s = Stats::default();
        s.record(70224, 16742, true);
        s.record(70224, 16743, false);
        assert_eq!((s.late, s.frames, s.cycles, s.peak), (1, 1, 140448, 16743));
    }
}
