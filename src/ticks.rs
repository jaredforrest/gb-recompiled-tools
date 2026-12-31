//! Count actual synchronization intervals in a simulator tick-profile log.
//! No host or simulated elapsed times are used for performance predictions.
use super::{PathBuf, Result, ensure, fs, trace};
use anyhow::Context;
use trace::numbers;

const BINS: &str = "0-4 5-12 13-24 25-80 81-255 256-455 456-4095 4096+";
const FIELDS: [(&str, &str); 4] = [
    ("calls", BINS),
    ("cycles", BINS),
    (
        "lcd",
        "hblank vblank oam draw within_mode hblank_stat ime halted",
    ),
    (
        "devices",
        "compiled_owner dma serial timer pending_ime rtc_flag audio_pending unsynced",
    ),
];
type Record = [[u64; 8]; 4];

fn read(text: &str) -> Result<Vec<Record>> {
    let mut records = Vec::new();
    let mut pending = Vec::new();
    for line in text.lines() {
        if line.starts_with("TICKS ") {
            pending.push(numbers::<8>(line)?);
            ensure!(pending.len() <= 4, "extra tick group");
        } else if line.starts_with("T ") {
            let [index, _] = numbers(line)?;
            ensure!(index == records.len() as u64 + 1, "out of order slice");
            ensure!(pending.len() == 4, "incomplete tick record");
            records.push(std::array::from_fn(|i| pending[i]));
            pending.clear();
        } else if line == "COMPLETE" {
            ensure!(
                !records.is_empty() && pending.is_empty(),
                "incomplete replay"
            );
            return Ok(records);
        }
    }
    anyhow::bail!("missing COMPLETE")
}

pub fn run(log: PathBuf, mut spans: Vec<String>) -> Result<()> {
    let records = read(&fs::read_to_string(log)?)?;
    if spans.is_empty() {
        spans.push(format!("1-{}", records.len()));
    }
    println!("first,last,group,field,value");
    for span in spans {
        let (a, b) = span.split_once('-').context("expected first-last")?;
        let (start, end) = (a.parse::<usize>()?, b.parse::<usize>()?);
        ensure!(
            start > 0 && start <= end && end <= records.len(),
            "bad range"
        );
        let rows = &records[start - 1..end];
        for (i, (group, labels)) in FIELDS.iter().enumerate() {
            for (j, field) in labels.split_whitespace().enumerate() {
                let value = rows.iter().map(|record| record[i][j]).sum::<u64>();
                println!("{start},{end},{group},{field},{value}");
            }
        }
    }
    Ok(())
}

#[test]
fn reject_fragmented_or_unordered_ticks() {
    let group = "TICKS 0 1 2 3 4 5 6 7\n";
    let end = "T 1 999\nCOMPLETE\n";
    assert!(read(&format!("{}{end}", group.repeat(3))).is_err());
    let text = format!("{}{end}", group.repeat(4));
    assert_eq!(read(&text).unwrap()[0][2][7], 7);
    assert!(read(&text.replace("T 1", "T 2")).is_err());
    assert!(read(&text.replace("COMPLETE", "")).is_err());
}
