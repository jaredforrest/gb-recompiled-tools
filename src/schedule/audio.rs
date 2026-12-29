//! Bounds for a 31,250 Hz stream submitted in 512-sample blocks.
//! Model delivery at slice end. A real submission may arrive earlier.
use super::model::{Event, Time, US};

pub const BLOCK: Time = 16_384 * US;
#[derive(Default)]
pub struct Audio {
    pub arrivals: Vec<Time>,
    pub minimum: Time,
}

impl Audio {
    pub fn from_events(events: &[Event]) -> Self {
        let mut out = Self::default();
        for e in events {
            // DMG dots -> 44.1 kHz input -> 625/882 mono resampler.
            let samples = (e.end * 44_100 / (US * 1_000_000)) * 625 / 882;
            while (out.arrivals.len() as Time) < samples / 512 {
                let start = BLOCK * out.arrivals.len() as Time;
                out.minimum = out.minimum.max(e.finish.saturating_sub(start));
                out.arrivals.push(e.finish);
            }
        }
        out
    }

    // Count submitted but unstarted blocks in an ideal output queue.
    // Keep the playout clock fixed even if the data arrives late.
    pub fn stats(&self, delay: Time) -> (usize, usize) {
        let mut late = 0;
        let mut queued = 0;
        for (i, &arrival) in self.arrivals.iter().enumerate() {
            late += usize::from(arrival > delay + BLOCK * i as Time);
            let started = arrival.saturating_sub(delay).div_ceil(BLOCK);
            queued = queued.max((i + 1).saturating_sub(started as usize));
        }
        (late, queued)
    }
}
