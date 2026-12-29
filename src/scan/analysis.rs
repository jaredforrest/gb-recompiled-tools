//! Read the pinned analyzer's record stream without relying on C++ object layouts.
use super::{PAGE, discovery::access_kind, output};
use anyhow::{Context, Result, bail, ensure};
use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

struct Site {
    bank: usize,
    address: usize,
    length: usize,
    cycles: u8,
    branch: u8,
    kind: &'static str,
    valid: bool,
}

fn parse_site(line: &str) -> Result<Site> {
    let mut fields = line.split_ascii_whitespace();
    let [
        bank,
        address,
        length,
        cycles,
        branch,
        opcode,
        cb,
        valid,
        call,
        ret,
        jump,
    ] = std::array::from_fn(|_| fields.next().unwrap_or_default());
    ensure!(fields.next().is_none(), "Extra analyzer fields");
    let kind = classify(
        opcode.parse()?,
        cb.parse()?,
        flag(call)?,
        flag(ret)?,
        flag(jump)?,
    );
    Ok(Site {
        bank: bank.parse()?,
        address: address.parse()?,
        length: length.parse()?,
        cycles: cycles.parse()?,
        branch: branch.parse()?,
        kind,
        valid: flag(valid)?,
    })
}

fn classify(opcode: u8, cb: u8, call: bool, ret: bool, jump: bool) -> &'static str {
    match (opcode, call, ret, jump) {
        (0xe9, ..) => "indirect",
        (_, true, ..) => "call",
        (_, _, true, _) => "return",
        (_, _, _, true) => "branch",
        _ => access_kind(opcode, cb),
    }
}

fn flag(value: &str) -> Result<bool> {
    match value {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => bail!("Invalid analyzer flag"),
    }
}

impl Site {
    fn index(&self, size: usize) -> Option<usize> {
        let offset = self.address % PAGE;
        (self.valid
            && self.bank < size / PAGE
            && self.address < 0x8000
            && (1..=PAGE - offset).contains(&self.length))
        .then(|| self.bank * PAGE + offset)
    }
}

fn records(input: impl BufRead, mut visit: impl FnMut(&str) -> Result<()>) -> Result<()> {
    let mut started = false;
    for line in input.lines() {
        let line = line?;
        if !started {
            if line == "GBSCAN/1" {
                started = true;
            } else {
                println!("{line}");
            }
        } else if line == "END" {
            return Ok(());
        } else {
            visit(&line)?;
        }
    }
    bail!("Incomplete analyzer output")
}

fn analyze(rom: &Path, mode: &str, visit: impl FnMut(&str) -> Result<()>) -> Result<()> {
    let program = env::current_exe()?.with_file_name("gbselect");
    let mut child = Command::new(program)
        .args([
            "--analysis-records".as_ref(),
            rom.as_os_str(),
            mode.as_ref(),
        ])
        .env_remove("S3_PC_MAP")
        .stdout(Stdio::piped())
        .spawn()
        .context("Build gbselect alongside gbscan")?;
    let stream = child.stdout.take().context("Missing analyzer output")?;
    let result = records(BufReader::new(stream), visit);
    let status = child.wait()?;
    result?;
    ensure!(status.success(), "Analyzer failed: {status}");
    Ok(())
}

pub(super) fn scan(rom: &[u8], trace: &[u8], dir: &Path) -> Result<(Vec<u8>, Vec<u8>)> {
    // Both analyzer passes must see the same bytes as branch discovery.
    let tmp = tempfile::tempdir()?;
    let snapshot = tmp.path().join("input.gb");
    fs::write(&snapshot, rom)?;
    let mut direct = vec![0; rom.len()];
    analyze(&snapshot, "reachable", |line| {
        if let Some(raw) = line.strip_prefix("I ") {
            let op = parse_site(raw)?;
            if let Some(i) = op.index(rom.len()) {
                direct[i] = 1;
            }
        } else {
            ensure!(line.starts_with("D "), "Unknown analyzer record");
        }
        Ok(())
    })?;
    let candidates = broad_scan(&snapshot, trace, &direct, dir)?;
    Ok((direct, candidates))
}

fn broad_scan(snapshot: &Path, trace: &[u8], direct: &[u8], dir: &Path) -> Result<Vec<u8>> {
    let mut candidates = vec![0; trace.len()];
    let mut sites = output(dir, "sites.csv")?;
    let mut issues = output(dir, "diagnostics.csv")?;
    writeln!(
        sites,
        "bank,pc,length,cycles,branch_cycles,kind,observed,entry_driven"
    )?;
    writeln!(issues, "bank,pc,kind,status")?;
    analyze(snapshot, "broad", |line| {
        if let Some(diagnostic) = line.strip_prefix("D ") {
            writeln!(issues, "{diagnostic}")?;
            return Ok(());
        }
        let op = parse_site(line.strip_prefix("I ").context("Unknown analyzer record")?)?;
        if let Some(i) = op.index(trace.len()) {
            candidates[i] = 1;
            writeln!(
                sites,
                "{},{},{},{},{},{},{},{}",
                op.bank,
                op.address,
                op.length,
                op.cycles,
                op.branch,
                op.kind,
                u8::from(trace[i] != 0),
                direct[i]
            )?;
        }
        Ok(())
    })?;
    sites.flush()?;
    issues.flush()?;
    Ok(candidates)
}

#[cfg(test)]
mod tests;
