//! Whole-cartridge scan and budgeted recovery of unobserved branch arms.
mod analysis;
mod discovery;
mod engine;
mod report;

use anyhow::{Context, Result, ensure};
use std::{
    ffi::OsString,
    fs,
    io::{BufWriter, Write},
    path::Path,
};

const PAGE: usize = 0x4000;
const USAGE: &str = "Usage: gbscan ROM NEW_DIRECTORY [PC_MAP MAX_ADDED_INSTRUCTIONS]";

fn pc(index: usize) -> usize {
    if index < PAGE {
        index
    } else {
        PAGE + index % PAGE
    }
}

fn output(dir: &Path, name: &str) -> Result<BufWriter<fs::File>> {
    Ok(BufWriter::new(fs::File::create_new(dir.join(name))?))
}

fn budget(arg: &OsString) -> Result<usize> {
    let s = arg.to_str().context("Bad budget")?;
    ensure!(s.bytes().all(|x| x.is_ascii_digit()), "Bad budget");
    s.parse().context("Bad budget")
}

fn load_map(path: &Path, size: usize) -> Result<Vec<u8>> {
    let bytes = fs::read(path)?;
    ensure!(
        bytes.len() == size && bytes.iter().all(|b| matches!(b, 0 | 1 | 3)),
        "Expected one 0, 1 or 3 per physical ROM byte"
    );
    Ok(bytes)
}

pub fn run(args: &[OsString]) -> Result<()> {
    ensure!(matches!(args.len(), 2 | 4), USAGE);
    let limit = args.get(3).map(budget).transpose()?.unwrap_or(0);
    let rom = fs::read(&args[0])?;
    let size = rom.len();
    ensure!(
        (2 * PAGE..=512 * PAGE).contains(&size) && size.is_multiple_of(PAGE),
        "Expected 2..512 complete banks"
    );
    let trace = match args.get(2) {
        Some(path) => load_map(path.as_ref(), size)?,
        None => vec![0; size],
    };
    let dir = Path::new(&args[1]);
    fs::create_dir(dir).context("Use a fresh output directory")?;
    let (direct, candidates) = analysis::scan(&rom, &trace, dir)?;
    let mut selected = trace.clone();
    let added = report::select(&rom, &trace, &mut selected, limit, dir)?;
    report::banks(&trace, (&direct, &candidates), &selected, added, dir)?;
    fs::write(dir.join("candidates.map"), candidates)?;
    if args.len() == 4 {
        save_selection(dir, &selected)?;
    }
    Ok(())
}

fn save_selection(dir: &Path, selected: &[u8]) -> Result<()> {
    let mut entries = output(dir, "entries.txt")?;
    for (i, &value) in selected.iter().enumerate() {
        if value == 3 {
            writeln!(entries, "{}:{:x}", i / PAGE, pc(i))?;
        }
    }
    entries.flush()?;
    fs::write(dir.join("pcs"), selected)?;
    Ok(())
}

/// Ordered bank and CPU addresses for the Rust cartridge compiler.
pub fn instruction_sites(rom: &[u8], broad: bool) -> Result<Vec<gb_static::Site>> {
    ensure!(
        (2 * PAGE..=512 * PAGE).contains(&rom.len()) && rom.len().is_multiple_of(PAGE),
        "Expected 2..512 complete banks"
    );
    Ok(engine::analyze(rom, broad)
        .sites
        .into_iter()
        .map(|(bank, pc)| gb_static::Site {
            bank: bank as u16,
            pc: pc as u16,
        })
        .collect())
}

#[cfg(test)]
mod tests;
