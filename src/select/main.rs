//! Generate a private, standalone Rust cartridge from a banked DMG ROM.
use anyhow::{Context, Result, ensure};
use clap::Parser;
use gb_static::{Instruction, Site, emit_partitioned as emit, reachable};
use std::{env, fs, path::PathBuf};

mod project;
const PAGE: usize = 0x4000;

#[derive(Parser)]
#[command(about = "Compile DMG instruction starts into a standalone Rust cartridge crate")]
struct Options {
    rom: PathBuf,
    /// A new directory for the generated crate.
    #[arg(short, long)]
    output: PathBuf,
    /// Roots in gbscan entries.txt format (decimal bank, hexadecimal address).
    #[arg(long)]
    use_trace: Option<PathBuf>,
    /// Disable speculative scanning and all-bank seeding.
    #[arg(long)]
    reachable_only: bool,
    /// Maximum candidate starts in physical order (0 for unlimited).
    #[arg(long, default_value_t = 0)]
    limit: usize,
    /// Directory containing the Rust runtime's Cargo.toml and src/.
    #[arg(long, default_value = concat!(env!("CARGO_MANIFEST_DIR"), "/rust"))]
    runtime_dir: PathBuf,
}

fn parse_entry(line: &str, size: usize) -> Result<Site> {
    let (bank, pc) = line.split_once(':').context("Expected bank:address")?;
    let bank: u16 = bank.parse()?;
    let pc = u16::from_str_radix(pc, 16)?;
    ensure!(
        usize::from(bank) < size / PAGE && pc < 0x8000 && (bank == 0) == (pc < 0x4000),
        "Entry outside its ROM window"
    );
    Ok(Site { bank, pc })
}

fn entries(trace: &str, size: usize) -> Result<Vec<Site>> {
    let mut roots = Vec::new();
    for (index, line) in trace.lines().enumerate() {
        let line = line.trim();
        if !line.is_empty() {
            roots.push(
                parse_entry(line, size).with_context(|| format!("Trace line {}", index + 1))?,
            );
        }
    }
    Ok(roots)
}

fn physical(index: usize) -> Site {
    let bank = (index / PAGE) as u16;
    let pc = (index % PAGE + if bank == 0 { 0 } else { PAGE }) as u16;
    Site { bank, pc }
}

fn selected(rom: &[u8], map: &[u8], roots: &[Site], limit: usize) -> Result<Vec<Instruction>> {
    ensure!(
        map.len() == rom.len() && map.iter().all(|b| matches!(b, 0 | 1 | 3)),
        "Invalid PC map"
    );
    for site in roots {
        let offset = usize::from(site.bank) * PAGE + usize::from(site.pc) % PAGE;
        ensure!(map[offset] != 0, "Trace entry outside PC map at {site:?}");
    }
    // A physical map already describes the selection, including indirect
    // destinations and recovered branch arms with no explicit entry bit.
    Ok(map
        .iter()
        .enumerate()
        .filter(|(_, value)| **value != 0)
        .filter_map(|(i, _)| physical(i).decode(rom))
        .take(limit)
        .collect())
}

fn instructions(opts: &Options, rom: &[u8]) -> Result<Vec<Instruction>> {
    let trace = opts
        .use_trace
        .as_ref()
        .map(fs::read_to_string)
        .transpose()?
        .unwrap_or_default();
    let roots = entries(&trace, rom.len())?;
    let limit = if opts.limit == 0 {
        usize::MAX
    } else {
        opts.limit
    };
    if let Some(path) = env::var_os("S3_PC_MAP") {
        return selected(
            rom,
            &fs::read(path).context("Reading S3_PC_MAP")?,
            &roots,
            limit,
        );
    }
    let mut ops = reachable(rom, roots);
    for site in gbtools::instruction_sites(rom, !opts.reachable_only)? {
        if let Some(op) = site.decode(rom) {
            ops.insert(site, op);
        }
    }
    Ok(ops.into_values().take(limit).collect())
}

fn main() -> Result<()> {
    let opts = Options::parse();
    let rom = fs::read(&opts.rom)?;
    ensure!(
        (2 * PAGE..=512 * PAGE).contains(&rom.len())
            && rom.len().is_multiple_of(PAGE)
            && rom[0x143] != 0xc0,
        "Expected a complete DMG cartridge"
    );
    let ops = instructions(&opts, &rom)?;
    let total = ops.len();
    let (body, compiled) = emit(ops);
    project::write(&opts.runtime_dir, &opts.output, &rom, &body)?;
    eprintln!("{compiled}/{total} sites compiled. Other sites use the interpreter.");
    Ok(())
}

#[cfg(test)]
mod tests;
