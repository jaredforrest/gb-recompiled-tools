use anyhow::{Result, ensure};
use clap::{Parser, Subcommand};
use regex::Regex;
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
    /// Rebuild the dashboard and tables for the pinned geometry experiment.
    Geometry { root: PathBuf },
    /// Compare severe frames, consecutive misses and accumulated execution delay.
    Smoothness(smoothness::Options),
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
    /// Fuse or profile eligible instruction groups.
    Fuse(fuse::Options),
    /// Compact generated dispatch pages.
    Compact {
        root: PathBuf,
        #[arg(long)]
        keep_wrappers: bool,
    },
    /// Compare original and packed dispatch pages.
    Dispatch {
        original: PathBuf,
        packed: PathBuf,
        #[arg(default_value = "cc")]
        cc: PathBuf,
    },
    /// Pack paired return checks on a private copy of the runtime.
    Stops { root: PathBuf },
    /// Inline guarded ticks with a target-provided scheduler.
    Windows {
        root: PathBuf,
        #[arg(long)]
        fixed_bank_zero: bool,
    },
    /// Insert bounded-loop hooks into fused output.
    Loops { root: PathBuf },
}

fn files(root: &Path, prefix: &str) -> Result<Vec<PathBuf>> {
    let mut paths = vec![];
    for item in fs::read_dir(root)? {
        let item = item?;
        let name = item.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(prefix) && name.ends_with(".c") {
            paths.push(item.path())
        }
    }
    paths.sort();
    Ok(paths)
}

fn rewrite(root: &Path, mut pass: impl FnMut(&str) -> Result<String>) -> Result<()> {
    let mut updates = Vec::new();
    for path in files(root, "cart_funcs_")? {
        let source = fs::read_to_string(&path)?;
        let result = pass(&source)?;
        if result != source {
            updates.push((path, result));
        }
    }
    for (path, result) in updates {
        fs::write(path, result)?;
    }
    Ok(())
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

const END: &str =
    "    if (gbrt_generated_safepoint(ctx)) return;\n    if (ctx->single_step_mode) return;\n";
const INCLUDE: &str = "#include \"cart_internal.h\"";
fn sites() -> &'static Regex {
    re!(r"/\* ([^*\n]+) \*/\n(?:\w+:\n)?    /\* ([a-f0-9:]+) \*/")
}

mod compact;
mod deadlines;
mod differential;
mod dispatch;
mod emit;
mod fixture;
mod frames;
mod smoothness;
mod fuse;
mod geometry;
mod loops;
mod lower;
mod page;
#[cfg(test)]
mod probes;
mod samples;
mod stats;
mod stops;
mod trace;
#[cfg(test)]
mod trace_tests;
mod windows;
fn main() -> Result<()> {
    match Cli::parse().pass {
        Pass::Geometry { root } => geometry::run(&root),
        Pass::Smoothness(options) => smoothness::run(options),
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
        Pass::Fuse(options) => fuse::run(options),
        Pass::Compact {
            root,
            keep_wrappers,
        } => compact::run(&root, keep_wrappers),
        Pass::Dispatch {
            original,
            packed,
            cc,
        } => dispatch::run(&original, &packed, &cc),
        Pass::Windows {
            root,
            fixed_bank_zero,
        } => windows::run(&root, fixed_bank_zero),
        Pass::Loops { root } => loops::run(&root),
        Pass::Stops { root } => stops::run(&root),
    }
}
