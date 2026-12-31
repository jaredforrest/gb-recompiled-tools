//! Decode CPU reservation endings recorded on the emulation core.
use crate::{frames, trace};
use anyhow::{Context, Result, ensure};
use std::{fs, path::Path};

const OUTSIDE: usize = 304;
const SPECIAL: [&str; 9] = [
    "leave",
    "limit",
    "poll",
    "reti",
    "counter",
    "fold",
    "startup",
    "oam-read",
    "oam-write",
];

fn label(id: usize) -> Result<String> {
    if id == OUTSIDE {
        return Ok("other-frames".into());
    }
    if let Some(name) = SPECIAL.get(id) {
        return Ok((*name).into());
    }
    ensure!((16..OUTSIDE).contains(&id), "unknown reason {id}");
    let (kind, offset) = if id < 160 {
        ("read", id - 16)
    } else {
        ("write", id - 160)
    };
    let region = match offset {
        0..=127 => format!("FF{offset:02X}"),
        128 => "FFFF".into(),
        129 => "tiles".into(),
        130 => "map9800".into(),
        131 => "map9C00".into(),
        132 => "external".into(),
        133 => "OAM".into(),
        134 => "unused".into(),
        _ => anyhow::bail!("invalid bus region"),
    };
    Ok(format!("{kind}-{region}"))
}

fn unique<'a>(text: &'a str, prefix: &str) -> Result<&'a str> {
    let mut rows = text.lines().filter(|l| l.starts_with(prefix));
    let row = rows.next().context("missing diagnostic line")?;
    ensure!(rows.next().is_none(), "duplicate {prefix}");
    Ok(row)
}

fn decode(hex: &str, crc: &mut crc32fast::Hasher) -> Result<[u32; 8]> {
    ensure!(
        hex.len() == 64 && hex.as_bytes().iter().all(u8::is_ascii_hexdigit),
        "bad barrier row"
    );
    let mut fields = [0; 8];
    for (i, word) in fields.iter_mut().enumerate() {
        *word = u32::from_str_radix(&hex[i * 8..i * 8 + 8], 16)?;
        crc.update(&word.to_le_bytes());
    }
    Ok(fields)
}

fn report(text: &str) -> Result<String> {
    let footer = unique(text, "barrier_crc=")?;
    let workers = unique(text, "video_events=")?;
    let n = trace::field(footer, "frames")?;
    let mut crc = crc32fast::Hasher::new();
    let mut queued = 0u64;
    let mut cycles = 0u32;
    let mut previous = None;
    let mut csv = String::from("reason,ends,dots,queued,busy,wait_cycles,frames,queued_frames\n");
    for hex in text.lines().filter_map(|s| s.strip_prefix("BARRIER ")) {
        let [id, ends, dots, q, b, w, f, a] = decode(hex, &mut crc)?;
        ensure!(previous.is_none_or(|p| p < id), "unordered reason");
        previous = Some(id);
        ensure!(
            ends > 0 && ends <= dots && b <= q && q <= ends,
            "bad totals"
        );
        ensure!(
            a <= f && a <= q && f <= ends && u64::from(f) <= n,
            "bad coverage"
        );
        let name = label(id as usize)?;
        csv.push_str(&format!("{name},{ends},{dots},{q},{b},{w},{f},{a}\n"));
        queued += u64::from(q);
        cycles = cycles.wrapping_add(w);
    }
    let sum = format!("barrier_crc={:08x}", crc.finalize());
    ensure!(
        footer.split_whitespace().next() == Some(&sum),
        "barrier checksum mismatch"
    );
    ensure!(queued == trace::field(workers, "epochs")?, "lost epochs");
    ensure!(
        u64::from(cycles) == trace::field(workers, "wait")?,
        "lost wait cycles"
    );
    Ok(csv)
}

pub fn run(log: &Path, selection: &Path) -> Result<()> {
    let text = fs::read_to_string(log)?;
    let slices = trace::board(&text)?;
    let ids = fs::read_to_string(selection)?
        .lines()
        .map(str::parse::<usize>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    ensure!(ids.len() == slices.len(), "selection length");
    let mut count = 0;
    for f in frames::frames(&slices)? {
        let selected = &ids[f.first - 1..f.last];
        let id = selected[0];
        ensure!(id == 0 || id == f.index, "wrong frame index");
        ensure!(selected.iter().all(|&i| i == id), "partial frame");
        count += u64::from(id != 0);
    }
    let footer = unique(&text, "barrier_crc=")?;
    ensure!(
        count == trace::field(footer, "frames")?,
        "wrong frame count"
    );
    let selected = ids.into_iter().filter(|&i| i != 0).count() as u64;
    ensure!(
        selected == trace::field(footer, "slices")?,
        "wrong slice count"
    );
    print!("{}", report(&text)?);
    Ok(())
}

#[test]
fn checks_order_crc_and_worker_accounting() -> Result<()> {
    let words = [20u32, 9, 144, 4, 1, 57, 5, 3];
    let bytes = words.map(u32::to_le_bytes).concat();
    let crc = crc32fast::hash(&bytes);
    let row: String = words.iter().map(|x| format!("{x:08x}")).collect();
    let trace = format!(
        "video_events=5 epochs=4 wait=57\nBARRIER {row}\nbarrier_crc={crc:08x} frames=5 slices=5\n"
    );
    assert!(report(&trace)?.contains("read-FF04,9,144,4,1,57,5,3"));
    for bad in [
        trace.replace("wait=57", "wait=0"),
        trace.replace("epochs=4", "epochs=1"),
        trace.replace("BARRIER ", "BARRIER 0"),
        trace.replace("00000090", "00000091"),
        trace.replace("BARRIER ", &format!("BARRIER {row}\nBARRIER ")),
    ] {
        assert!(report(&bad).is_err());
    }
    Ok(())
}

#[test]
fn preserves_bus_direction_and_regions() -> Result<()> {
    assert_eq!(label(160 + 0x1c)?, "write-FF1C");
    assert_eq!(label(16 + 130)?, "read-map9800");
    assert_eq!(label(160 + 128)?, "write-FFFF");
    assert_eq!(label(3)?, "reti");
    assert!(label(15).is_err());
    assert!(label(303).is_err());
    Ok(())
}
