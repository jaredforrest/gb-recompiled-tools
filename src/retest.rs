//! Compare repeatability without treating correlated frames as independent
//! trials. Require identical guest timing and stage-four checkpoints.
use super::{PathBuf, Result, ensure, floor, frames, fs, trace};
use crate::{frames::Frame, trace::field};
use anyhow::Context;

#[derive(clap::Args)]
pub struct Options {
    #[arg(required = true, num_args = 2..)]
    logs: Vec<PathBuf>,
    #[arg(long, default_value_t = 1)]
    first: usize,
    #[arg(long)]
    last: Option<usize>,
}

fn pair_count(rows: &[Frame], threshold: u64) -> usize {
    rows.windows(2)
        .filter(|pair| pair.iter().all(|f| f.work > threshold))
        .count()
}

fn summary(rows: &[Frame]) -> String {
    let mut costs: Vec<_> = rows.iter().map(|f| f.work).collect();
    costs.sort_unstable();
    let n = costs.len();
    let under = costs.partition_point(|&us| us < 15_000);
    let severe = rows
        .iter()
        .filter(|f| f.first == f.last && f.work > 20_000)
        .count();
    let average = costs.iter().sum::<u64>() as f64 / n as f64;
    let p99 = costs[(99 * n).div_ceil(100) - 1];
    let pairs = pair_count(rows, 20_000);
    let over = rows.iter().filter(|f| f.work as f64 > f.budget()).count();
    format!("{n},{average:.2},{p99},{under},{over},{severe},{pairs}")
}

fn playback(text: &str) -> Result<String> {
    let metric = |prefix: &str, key| {
        let line = text
            .lines()
            .find(|l| l.starts_with(prefix))
            .context("missing output counter")?;
        field(line, key)
    };
    Ok(format!(
        "{},{},{}",
        metric("PLAYOUT ", "late_slices")?,
        metric("PANEL ", "calls")?,
        metric("DRIVER ", "dropped")?
    ))
}

pub fn run(options: Options) -> Result<()> {
    let first = options
        .first
        .checked_sub(1)
        .context("frames start at one")?;
    let reference = fs::read_to_string(&options.logs[0])?;
    let base = trace::board(&reference)?;
    let mut samples = Vec::new();
    let mut lines = Vec::new();
    for (i, path) in options.logs.iter().enumerate() {
        let text = fs::read_to_string(path)?;
        floor::matched_output(&reference, &text)?;
        let stream = trace::board(&text)?;
        ensure!(trace::aligned(&base, &stream), "mismatched guest clocks");
        let frames = frames::frames(&stream)?;
        let end = options.last.unwrap_or(frames.len());
        ensure!(first < end && end <= frames.len(), "invalid frame range");
        let part = &frames[first..end];
        lines.push(format!("{},{},{}", i + 1, summary(part), playback(&text)?));
        samples.push(part.to_vec());
    }
    println!(
        "run,frames,mean_us,p99_us,under15,over_guest,ordinary_over20,pairs_over20,\
            full_late_slices,full_panel_calls,full_dropped"
    );
    for line in lines {
        println!("{line}");
    }
    let persistent = |limit| {
        (0..samples[0].len())
            .filter(|&i| samples.iter().all(|run| run[i].work > limit))
            .count()
    };
    eprintln!(
        "Over 15 ms in all runs = {}, over 20 ms in all runs = {}",
        persistent(15_000),
        persistent(20_000)
    );
    Ok(())
}

#[test]
fn thresholds_and_overlapping_pairs() {
    let mut rows = [15_000, 20_000, 20_001, 20_002, 20_003].map(|work| Frame {
        work,
        dots: 70224,
        first: 1,
        last: 1,
        ..Frame::default()
    });
    rows[3].last = 2;
    assert_eq!(pair_count(&rows, 20_000), 2);
    assert_eq!(summary(&rows), "5,19001.20,20003,0,4,2,2");
}
