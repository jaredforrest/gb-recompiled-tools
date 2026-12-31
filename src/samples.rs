use super::{PathBuf, Result, ensure, frames, fs, hex, trace};
use std::collections::HashMap;
use std::io::Write;
use trace::{Slice, aligned, board};
pub fn packets(log: &str, count: usize) -> Result<Vec<Vec<u32>>> {
    let mut rows = vec![];
    let mut crc = crc32fast::Hasher::new();
    for m in re!(r"(?m)^PCS (\d+) ([a-f0-9]*)$").captures_iter(log) {
        ensure!(
            m[1].parse::<usize>()? == rows.len() + 1 && m[2].len().is_multiple_of(8),
            "invalid PC packet"
        );
        let n = m[2].len() / 8;
        ensure!(n < 64, "saturated sampler");
        crc.update(&(n as u32).to_le_bytes());
        let mut row = vec![];
        for word in m[2].as_bytes().as_chunks::<8>().0 {
            let pc = hex(std::str::from_utf8(word)?)?;
            crc.update(&pc.to_le_bytes());
            row.push(pc);
        }
        rows.push(row);
    }
    let mut sums = re!(r"(?m)^pcs_crc=([a-f0-9]{8})$").captures_iter(log);
    let sum = sums
        .next()
        .ok_or_else(|| anyhow::anyhow!("missing checksum"))?;
    ensure!(
        rows.len() == count && sums.next().is_none() && hex(&sum[1])? == crc.finalize(),
        "invalid PC recording"
    );
    Ok(rows)
}
type Symbol<'a> = (u64, u64, &'a str);
pub fn symbols(nm: &str) -> Result<Vec<Symbol<'_>>> {
    let mut result = vec![];
    for m in re!(r"(?m)^([0-9a-f]+) ([0-9a-f]+) [TtWw] (.+)$").captures_iter(nm) {
        let (_, [addr, size, name]) = m.extract();
        result.push((
            u64::from_str_radix(addr, 16)?,
            u64::from_str_radix(size, 16)?,
            name,
        ));
    }
    ensure!(!result.is_empty(), "expected nm -nSC");
    result.sort_unstable();
    Ok(result)
}
pub fn lookup<'a>(table: &[Symbol<'a>], pc: u32) -> &'a str {
    let pc = u64::from(pc);
    let n = table.partition_point(|s| s.0 <= pc);
    if n > 0 && pc - table[n - 1].0 < table[n - 1].1 {
        table[n - 1].2
    } else {
        "unknown"
    }
}
const COLUMNS: [&str; 9] = [
    "compiled",
    "CPU helpers",
    "memory",
    "bulk memory",
    "PPU",
    "audio",
    "timing",
    "presentation",
    "other",
];
pub fn category(name: &str) -> usize {
    let any = |words: &[&str]| words.iter().any(|w| name.contains(w));
    let prefix = |words: &[&str]| words.iter().any(|w| name.starts_with(w));
    match name {
        "memcmp" | "memcpy" | "memmove" | "memset" => 3,
        _ if name.contains("::ppu::") || prefix(&["ppu_", "s3_invalidate"]) => 4,
        _ if any(&[
            "read8",
            "write8",
            "bus_",
            "cold_load",
            "cold_store",
            "stack_",
            "mbc_",
            "dma_",
            "hl_read_auto",
            "hl_write_auto",
        ]) =>
        {
            2
        }
        _ if any(&["audio", "ink_sample"]) => 5,
        _ if any(&["tick", "timer_", "s3_window", "gb_sync", "gb_add_cycles"]) => 6,
        _ if prefix(&["body_", "native_"]) => 0,
        _ if name == "extra_rom"
            || prefix(&["gb_", "gbrt_"])
            || any(&["::gbrt::cartridge::", "interpreter"]) =>
        {
            1
        }
        _ if any(&["pack", "ink_rows"]) || name == "board_present" => 7,
        _ => 8,
    }
}
fn count(prior: &[Slice], pcs: &[Vec<u32>], table: &[Symbol], path: Option<PathBuf>) -> Result<()> {
    let mut counts = HashMap::new();
    let mut records = format!("frame,baseline_us,samples,{}\r\n", COLUMNS.join(","));
    for f in frames::frames(prior)? {
        let mut locations = [0usize; 9];
        let group = if f.work > 15000 { "late" } else { "pass" };
        for pc in pcs[f.first - 1..f.last].iter().flatten() {
            let name = lookup(table, *pc);
            let kind = category(name);
            let next = counts.len();
            counts
                .entry((group, kind, name))
                .or_insert((0usize, next))
                .0 += 1;
            locations[kind] += 1;
        }
        let total = locations.iter().sum::<usize>();
        let fields = locations.map(|n| n.to_string()).join(",");
        records += &format!("{},{},{total},{fields}\r\n", f.index, f.work);
    }
    if let Some(path) = path {
        fs::File::create(path)?.write_all(records.as_bytes())?;
    }
    let mut results = counts.into_iter().collect::<Vec<_>>();
    results.sort_by_key(|(_, (n, order))| (std::cmp::Reverse(*n), *order));
    println!("baseline,category,symbol,samples\r");
    for ((group, kind, name), (n, _)) in results {
        let label = if name.contains([',', '"']) {
            format!("\"{}\"", name.replace('"', "\"\""))
        } else {
            name.into()
        };
        println!("{group},{},{label},{n}\r", COLUMNS[kind]);
    }
    Ok(())
}
pub fn run(
    baseline: PathBuf,
    capture: PathBuf,
    nm: PathBuf,
    per_frame: Option<PathBuf>,
) -> Result<()> {
    let capture = fs::read_to_string(capture)?;
    let run = board(&capture)?;
    let mut prior = board(&fs::read_to_string(baseline)?)?;
    prior.truncate(run.len());
    ensure!(aligned(&prior, &run), "guest mismatch");
    let pcs = packets(&capture, run.len())?;
    count(&prior, &pcs, &symbols(&fs::read_to_string(nm)?)?, per_frame)
}

mod dual;
pub(crate) use dual::{dual, dual_packets};
