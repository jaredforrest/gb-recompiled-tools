use super::*;
use std::collections::HashMap;
use std::io::Write;
use trace::*;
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

// Each record stores one guest slice, eight counters, two sample counts,
// then the tagged PCs of the producer core followed by the worker core.
fn dual_packets(log: &str) -> Result<Vec<Vec<u32>>> {
    let mut rows: Vec<Vec<u32>> = Vec::new();
    let mut crc = crc32fast::Hasher::new();
    for line in log.lines().filter(|line| line.starts_with("DUAL ")) {
        let mut parts = line.split_whitespace().skip(1);
        let index: usize = parts.next().unwrap_or("").parse()?;
        if index == rows.len() {
            rows.push(Vec::new());
        }
        ensure!(Some(index) == rows.len().checked_sub(1), "unexpected packet order");
        let text = parts.next().unwrap_or("");
        ensure!(
            parts.next().is_none()
                && (8..=128).contains(&text.len())
                && text.len().is_multiple_of(8)
        );
        for chunk in text.as_bytes().as_chunks::<8>().0 {
            let word = hex(std::str::from_utf8(chunk)?)?;
            crc.update(&word.to_le_bytes());
            rows[index].push(word);
        }
    }
    let mut checksums = log
        .lines()
        .filter_map(|line| line.strip_prefix("dual_crc="));
    ensure!(
        !rows.is_empty()
            && hex(checksums.next().unwrap_or(""))? == crc.finalize()
            && checksums.next().is_none(),
        "invalid dual capture checksum"
    );
    let mut previous = 0;
    for row in &rows {
        ensure!(
            row.len() >= 11
                && row[0] > previous
                && row[9] < 64
                && row[10] < 64
                && row.len() == 11 + (row[9] + row[10]) as usize,
            "invalid dual capture record"
        );
        previous = row[0];
    }
    Ok(rows)
}

pub fn dual(baseline: PathBuf, capture: PathBuf, nm: PathBuf, path: PathBuf) -> Result<()> {
    let capture = fs::read_to_string(capture)?;
    let run = board(&capture)?;
    let base = board(&fs::read_to_string(baseline)?)?;
    ensure!(aligned(&base, &run), "guest mismatch");
    let nm = fs::read_to_string(nm)?;
    let table = symbols(&nm)?;
    let frames = frames::frames(&base)?;
    let mut totals = std::collections::BTreeMap::new();
    let mut header = String::from(
        "frame,slice,baseline_us,probe_us,remote,local,partial_pixels,wait_us,draw_us,worker_us,imiss,accesses,pack_us",
    );
    for c in 0..2 {
        header.push_str(&format!(",core{c}_other_task"));
        for name in COLUMNS {
            header.push_str(&format!(",core{c}_{name}"));
        }
    }
    println!("{header}");
    for row in dual_packets(&capture)? {
        let i = row[0] as usize;
        let f = frames
            .iter()
            .find(|f| f.first == i && f.last == i)
            .ok_or_else(|| anyhow::anyhow!("expected ordinary frame"))?;
        let cost = |v: u32| f64::from(v) / 40.;
        let mut line = format!(
            "{},{i},{},{},{},{},{},{},{},{},{},{},{}",
            f.index,
            f.work,
            run[i - 1].work,
            row[1],
            row[2],
            row[3],
            cost(row[4]),
            cost(row[5]),
            cost(row[6]),
            row[7],
            row[8],
            run[i - 1].a as f64 / 40.
        );
        let (a, b) = row[11..].split_at(row[9] as usize);
        for (core, pcs) in [a, b].into_iter().enumerate() {
            let mut counts = [0usize; 10];
            for &tag in pcs {
                let name = lookup(&table, tag & 0x7fff_ffff);
                let owner = tag >> 31 == 0;
                let slot = if owner { 1 + category(name) } else { 0 };
                counts[slot] += 1;
                *totals.entry((core, owner, name)).or_insert(0usize) += 1;
            }
            for n in counts {
                line.push_str(&format!(",{n}"));
            }
        }
        println!("{line}");
    }
    let mut out = fs::File::create(path)?;
    writeln!(out, "core,owner,symbol,samples")?;
    for ((core, owner, name), n) in totals {
        writeln!(out, "{core},{owner},\"{}\",{n}", name.replace('"', "\"\""))?;
    }
    Ok(())
}

#[test]
fn sparse_dual_integrity() {
    let words = [7u32, 0, 0, 0, 1, 2, 3, 4, 5, 1, 1, 0x42000001, 0xc2000002];
    let packet = words.iter().map(|x| format!("{x:08x}")).collect::<String>();
    let bytes: Vec<_> = words.iter().flat_map(|v| v.to_le_bytes()).collect();
    let log = format!(
        "DUAL 0 {}\nDUAL 0 {}\ndual_crc={:08x}\n",
        &packet[..64],
        &packet[64..],
        crc32fast::hash(&bytes)
    );
    assert_eq!(dual_packets(&log).unwrap()[0], words);
    assert!(dual_packets(&log.replace("c2000002", "42000002")).is_err());
    assert!(dual_packets(&log.replace("DUAL 0", "DUAL 1")).is_err());
}
