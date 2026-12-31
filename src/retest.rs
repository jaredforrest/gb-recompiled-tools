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
    /// Also report frames above 15 ms in every one of the first N logs.
    #[arg(long)]
    cohort: Option<usize>,
    /// Write one frame number per slice, zero outside the intersection of the cohort logs (default all).
    #[arg(long)]
    barrier_frames: Option<PathBuf>,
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
    if let Some(n) = options.cohort {
        report_cohort(&samples, n)?;
    }
    if let Some(path) = options.barrier_frames {
        let n = options.cohort.unwrap_or(samples.len());
        export_selection(&samples[..n], base.len(), path)?;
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

// Keep the selection fixed across all candidates. Reporting a new miss
// outside the cohort prevents moving a stall from counting as a win.
fn report_cohort(runs: &[Vec<Frame>], n: usize) -> Result<()> {
    ensure!(n > 0 && n <= runs.len(), "invalid number of reference logs");
    let selected: Vec<_> = (0..runs[0].len())
        .map(|i| runs[..n].iter().all(|run| run[i].work > 15_000))
        .collect();
    let count = selected.iter().filter(|&&v| v).count();
    ensure!(count > 0, "no common misses");
    eprintln!("cohort_run,selected,mean_us,below15,other_at_or_above15,pairs_over15");
    for (index, run) in runs.iter().enumerate() {
        let costs = run.iter().map(|f| f.work);
        let (sum, below, other) = cohort_totals(costs.zip(selected.iter().copied()));
        let mean = sum as f64 / count as f64;
        let pairs = pair_count(run, 15_000);
        eprintln!("{},{count},{mean:.2},{below},{other},{pairs}", index + 1);
    }
    Ok(())
}

fn cohort_totals(samples: impl Iterator<Item = (u64, bool)>) -> (u64, usize, usize) {
    let mut totals = (0, 0, 0);
    for (cost, included) in samples {
        if included {
            totals.0 += cost;
            totals.1 += usize::from(cost < 15_000);
        } else {
            totals.2 += usize::from(cost >= 15_000);
        }
    }
    totals
}

#[test]
fn cohort_tracks_recoveries_and_external_misses_separately() {
    let samples = [
        (14999, true),
        (15000, true),
        (15001, true),
        (15000, false),
        (10000, false),
    ];
    assert_eq!(cohort_totals(samples.into_iter()), (45000, 1, 1));
}

fn export_selection(runs: &[Vec<Frame>], count: usize, path: PathBuf) -> Result<()> {
    use std::io::Write;
    let mut ids = vec![0; count];
    for (i, f) in runs[0].iter().enumerate() {
        if runs.iter().all(|run| run[i].work > 15_000) {
            ids[f.first - 1..f.last].fill(f.index);
        }
    }
    ensure!(ids.iter().any(|&id| id != 0), "empty selection");
    let mut output = std::io::BufWriter::new(fs::File::create_new(path)?);
    for id in ids {
        writeln!(output, "{id}")?;
    }
    output.flush()?;
    Ok(())
}

#[test]
fn selection_keeps_all_slices_and_excludes_exact_deadlines() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("selection");
    let mut a = Frame { index: 4, first: 5, last: 7, work: 15001, ..Frame::default() };
    let b = Frame { index: 5, first: 8, last: 8, ..a };
    let first = vec![a, b];
    a.work = 16000;
    let second = vec![a, Frame { work: 15000, ..b }];
    export_selection(&[first, second], 8, path.clone())?;
    assert_eq!(fs::read_to_string(path)?, "0\n0\n0\n0\n4\n4\n4\n0\n");
    Ok(())
}
