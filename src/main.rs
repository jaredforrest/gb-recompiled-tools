use anyhow::{Result, ensure};
use clap::{Parser, Subcommand};
#[cfg(feature = "legacy-c")]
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
    /// Write the synthetic four-bank regression cartridge and execution trace.
    Fixture { directory: PathBuf },
    /// Rebuild the dashboard and tables for the pinned geometry experiment.
    Geometry { root: PathBuf },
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
    #[cfg(feature = "legacy-c")]
    /// Fuse or profile eligible instruction groups.
    Fuse(fuse::Options),
    #[cfg(feature = "legacy-c")]
    /// Compact generated dispatch pages.
    Compact {
        root: PathBuf,
        #[arg(long)]
        keep_wrappers: bool,
    },
    #[cfg(feature = "legacy-c")]
    /// Compare original and packed dispatch pages.
    Dispatch {
        original: PathBuf,
        packed: PathBuf,
        #[arg(default_value = "cc")]
        cc: PathBuf,
    },
    #[cfg(feature = "legacy-c")]
    /// Pack paired return checks on a private copy of the runtime.
    Stops { root: PathBuf },
    #[cfg(feature = "legacy-c")]
    /// Inline guarded ticks with a target-provided scheduler.
    Windows {
        root: PathBuf,
        #[arg(long)]
        fixed_bank_zero: bool,
    },
    #[cfg(feature = "legacy-c")]
    /// Insert bounded-loop hooks into fused output.
    Loops { root: PathBuf },
}

#[cfg(feature = "legacy-c")]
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

#[cfg(feature = "legacy-c")]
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

#[cfg(feature = "legacy-c")]
const END: &str =
    "    if (gbrt_generated_safepoint(ctx)) return;\n    if (ctx->single_step_mode) return;\n";
#[cfg(feature = "legacy-c")]
const INCLUDE: &str = "#include \"cart_internal.h\"";
#[cfg(feature = "legacy-c")]
fn sites() -> &'static Regex {
    re!(r"/\* ([^*\n]+) \*/\n(?:\w+:\n)?    /\* ([a-f0-9:]+) \*/")
}

#[cfg(feature = "legacy-c")]
mod compact;
mod deadlines;
mod differential;
#[cfg(feature = "legacy-c")]
mod dispatch;
#[cfg(feature = "legacy-c")]
mod emit;
mod fixture;
mod frames;
#[cfg(feature = "legacy-c")]
mod fuse;
mod geometry;
#[cfg(feature = "legacy-c")]
mod loops;
#[cfg(feature = "legacy-c")]
mod lower;
#[cfg(feature = "legacy-c")]
mod page;
#[cfg(all(test, feature = "legacy-c"))]
mod probes;
mod samples;
mod stats;
#[cfg(feature = "legacy-c")]
mod stops;
mod trace;
#[cfg(test)]
mod trace_tests;
#[cfg(feature = "legacy-c")]
mod windows;
fn main() -> Result<()> {
    match Cli::parse().pass {
        Pass::Fixture { directory } => fixture::write(&directory),
        Pass::Geometry { root } => geometry::run(&root),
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
        #[cfg(feature = "legacy-c")]
        Pass::Fuse(options) => fuse::run(options),
        #[cfg(feature = "legacy-c")]
        Pass::Compact {
            root,
            keep_wrappers,
        } => compact::run(&root, keep_wrappers),
        #[cfg(feature = "legacy-c")]
        Pass::Dispatch {
            original,
            packed,
            cc,
        } => dispatch::run(&original, &packed, &cc),
        #[cfg(feature = "legacy-c")]
        Pass::Windows {
            root,
            fixed_bank_zero,
        } => windows::run(&root, fixed_bank_zero),
        #[cfg(feature = "legacy-c")]
        Pass::Loops { root } => loops::run(&root),
        #[cfg(feature = "legacy-c")]
        Pass::Stops { root } => stops::run(&root),
    }
}
