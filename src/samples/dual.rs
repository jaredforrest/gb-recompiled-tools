use super::{
    COLUMNS, PathBuf, Result, Symbol, Write, aligned, board, category, ensure, frames, fs,
    hex, lookup, symbols,
};
fn header() {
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
}
// Each record stores one guest slice, eight counters, two sample counts,
// then the tagged PCs of the producer core followed by the worker core.
pub(crate) fn dual_packets(log: &str) -> Result<Vec<Vec<u32>>> {
    let mut rows: Vec<Vec<u32>> = Vec::new();
    let mut crc = crc32fast::Hasher::new();
    for line in log.lines().filter(|line| line.starts_with("DUAL ")) {
        let mut parts = line.split_whitespace().skip(1);
        let index: usize = parts.next().unwrap_or("").parse()?;
        if index == rows.len() {
            rows.push(Vec::new());
        }
        ensure!(
            Some(index) == rows.len().checked_sub(1),
            "unexpected packet order"
        );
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
    let cap = sample_capacity(log);
    let mut previous = 0;
    for row in &rows {
        ensure!(
            row.len() >= 11
                && row[0] > previous
                && row[9] < cap
                && row[10] < cap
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
    header();
    for row in dual_packets(&capture)? {
        let i = row[0] as usize;
        let f = frames
            .iter()
            .find(|f| f.first <= i && i <= f.last)
            .ok_or_else(|| anyhow::anyhow!("sample outside replay"))?;
        let cost = |v: u32| f64::from(v) / 40.;
        let mut line = format!(
            "{},{i},{},{},{},{},{},{},{},{},{},{},{}",
            f.index,
            base[i - 1].work,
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
        append_counts(&mut line, &table, &mut totals, [a, b]);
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

type Totals<'a> = std::collections::BTreeMap<(usize, bool, &'a str), usize>;
fn append_counts<'a>(
    line: &mut String,
    table: &[Symbol<'a>],
    totals: &mut Totals<'a>,
    lanes: [&[u32]; 2],
) {
    for (core, pcs) in lanes.into_iter().enumerate() {
        let mut counts = [0usize; 10];
        for &tag in pcs {
            let name = lookup(table, tag & 0x7fff_ffff);
            let owner = tag >> 31 == 0;
            let slot = if owner { 1 + category(name) } else { 0 };
            counts[slot] += 1;
            *totals.entry((core, owner, name)).or_insert(0usize) += 1;
        }
        for n in counts {
            line.push_str(&format!(",{n}"));
        }
    }
}

fn sample_capacity(log: &str) -> u32 {
    if log.lines().any(|s| s.starts_with("FLOOR stage=")) {
        192
    } else {
        64
    }
}
