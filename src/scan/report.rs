use super::{PAGE, discovery::discover, output, pc};
use anyhow::Result;
use std::{io::Write, path::Path};

pub(super) fn select(
    rom: &[u8],
    trace: &[u8],
    selected: &mut [u8],
    budget: usize,
    dir: &Path,
) -> Result<usize> {
    let mut out = output(dir, "arms.csv")?;
    writeln!(out, "bank,source,first,rejoin,instructions,selected")?;
    let (arms, mut busy) = discover(rom, trace);
    let mut added = 0;
    for arm in arms {
        let span = &mut busy[arm.start..arm.end];
        let count = arm.ops.len();
        let take = count <= budget - added && span.iter().all(|&v| v == 0);
        writeln!(
            out,
            "{},{},{},{},{count},{}",
            arm.start / PAGE,
            pc(arm.source),
            pc(arm.start),
            pc(arm.end),
            u8::from(take)
        )?;
        if !take {
            continue;
        }
        for i in arm.ops {
            selected[i] = 1;
        }
        selected[arm.start] = 3;
        span.fill(1);
        added += count;
    }
    out.flush()?;
    Ok(added)
}

pub(super) fn banks(
    trace: &[u8],
    direct: &[u8],
    candidates: &[u8],
    selected: &[u8],
    added: usize,
    dir: &Path,
) -> Result<()> {
    let mut out = output(dir, "banks.csv")?;
    writeln!(
        out,
        "bank,candidates,observed,intersection,added,entry_driven"
    )?;
    let banks = trace.len() / PAGE;
    let (mut statics, mut seen, mut overlap) = (0, 0, 0);
    for bank in 0..banks {
        let (mut sites, mut observed, mut both, mut extra, mut entry) = (0, 0, 0, 0, 0);
        for i in bank * PAGE..(bank + 1) * PAGE {
            entry += usize::from(direct[i]);
            sites += usize::from(candidates[i]);
            observed += usize::from(trace[i] != 0);
            both += usize::from(trace[i] != 0 && candidates[i] != 0);
            extra += usize::from(selected[i] != 0 && trace[i] == 0);
        }
        writeln!(out, "{bank},{sites},{observed},{both},{extra},{entry}")?;
        statics += sites;
        seen += observed;
        overlap += both;
    }
    out.flush()?;
    println!("banks={banks} static={statics} observed={seen} overlap={overlap} added={added}");
    Ok(())
}
