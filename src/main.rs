use anyhow::{Result, ensure};
use clap::{Parser, Subcommand};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    pass: Pass,
}
#[derive(Subcommand)]
enum Pass {
    /// Write the synthetic four-bank regression cartridge and execution trace.
    Fixture { directory: PathBuf },
    /// Rebuild the dashboard and tables for the pinned geometry experiment.
    Geometry { root: PathBuf },
    /// Compare severe frames, consecutive misses and accumulated execution delay.
    Smoothness(smoothness::Options),
    /// Replay recorded work against guest and panel clocks with bounded delay.
    Schedule(schedule::Options),
    /// Compare measured playout deadlines across an inclusive range of replay rows.
    Playout(playout::Options),
    /// Aggregate simulator tick histograms over inclusive first-last slice ranges.
    TickSummary { log: PathBuf, spans: Vec<String> },
    /// Compare repeated full-output trials and count persistent slow frames.
    Retest(retest::Options),
    /// Build a private full-output 40 MHz board image without flashing.
    PipelineBuild(pipeline::Options),
    /// Validate four matched cost probes and summarize completed intervals.
    Floor(floor::Options),
    /// Decode selected ordinary slices from both Xtensa tick hooks.
    DualSamples { baseline: PathBuf, capture: PathBuf, nm: PathBuf, symbols: PathBuf },
    /// Attribute sampled replay PCs to linked functions.
    PcSamples {
        baseline: PathBuf,
        capture: PathBuf,
        nm: PathBuf,
        #[arg(long)]
        per_frame: Option<PathBuf>,
    },
    /// Reconstruct board timing or QEMU work with a host probe.
    Frames {
        log: PathBuf,
        #[arg(long)]
        probe: Option<PathBuf>,
    },
    /// Match cache counters over a verified prefix.
    CacheWindows {
        control: PathBuf,
        candidate: PathBuf,
    },
    /// Compare measured frame deadlines.
    Deadlines(deadlines::Options),
    /// Check a synthetic or user-supplied cartridge against the interpreter.
    Differential(differential::Options),
}

// Compile each literal expression once, even on multi-bank cartridges.
macro_rules! re {
    ($expr:expr) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($expr).unwrap());
        &*PATTERN
    }};
}
fn hex(text: &str) -> Result<u32> {
    Ok(u32::from_str_radix(
        text.strip_prefix("0x").unwrap_or(text),
        16,
    )?)
}

mod deadlines;
mod differential;
mod fixture;
mod frames;
mod smoothness;
mod schedule;
mod playout;
mod floor;
mod geometry;
mod samples;
mod stats;
mod trace;
mod ticks;
mod pipeline;
mod retest;
#[cfg(test)]
mod trace_tests;

fn main() -> Result<()> {
    match Cli::parse().pass {
        Pass::Fixture { directory } => fixture::write(&directory),
        Pass::Geometry { root } => geometry::run(&root),
        Pass::Smoothness(options) => smoothness::run(options),
        Pass::Schedule(options) => schedule::run(options),
        Pass::Playout(options) => playout::run(options),
        Pass::TickSummary { log, spans } => ticks::run(log, spans),
        Pass::Retest(options) => retest::run(options),
        Pass::PipelineBuild(options) => pipeline::run(options),
        Pass::Floor(options) => floor::run(options),
        Pass::DualSamples { baseline, capture, nm, symbols } => samples::dual(baseline, capture, nm, symbols),
        Pass::PcSamples {
            baseline,
            capture,
            nm,
            per_frame,
        } => samples::run(baseline, capture, nm, per_frame),
        Pass::Frames { log, probe } => frames::export(&log, probe.as_deref()),
        Pass::CacheWindows { control, candidate } => frames::cache(&control, &candidate),
        Pass::Deadlines(options) => deadlines::run(options),
        Pass::Differential(options) => differential::verify(options),
    }
}
