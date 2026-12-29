//! Instrument only temporary copies prepared by probe-fetch or sim-fetch.
use std::{env, fs, io, path::Path};

const MARKERS: [&str; 6] = [
    "let y: u32 = (*ppu).ly as u32;\n    let bit: u32 = (1) << (y & 31);",
    "if !reuse_fetch_timing(ppu, &*active) {",
    "(*p).mode_cycles = u32::from(above.dots);",
    "dmg_pixels(p, ctx, dots);",
    "(*p).draw_x = end as u16;\n            return dots;",
    "phase = if (*ppu).draw_x == 160 {",
];
fn unique(source: &str, marker: &str) -> io::Result<usize> {
    let mut matches = source.match_indices(marker);
    match (matches.next(), matches.next()) {
        (Some((pos, _)), None) => Ok(pos + marker.len()),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("expected a unique marker {marker:?}"),
        )),
    }
}
fn renderer(mut src: String) -> io::Result<String> {
    if src.contains("static mut FETCH:") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "counters already installed",
        ));
    }
    for (index, marker) in MARKERS.iter().enumerate() {
        let pos = unique(&src, marker)?;
        src.insert_str(pos, &format!("\n            FETCH[{index}] += 1;"));
    }
    src.push_str("\npub(crate) static mut FETCH:[u32;6]=[0;6];\n");
    Ok(src)
}
fn host(mut script: String) -> io::Result<String> {
    let start = unique(&script, "/total += u64::from(play_slice/a")?;
    let offset = script[start..]
        .find('\n')
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "truncated route"))?;
    script.insert_str(start+offset,r#" #[cfg(raster_worker)] {let counts=super::ppu::FETCH; eprintln!("FETCH {counts:?}");super::ppu::FETCH=[0;6];}"#);
    Ok(script)
}
fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let folder = args
        .next()
        .expect("usage: fetch_counters TEMP_ROOT [--host]");
    let root = Path::new(&folder);
    let path = root.join("src/guest/ppu.rs");
    let source = renderer(fs::read_to_string(&path)?)?;
    if let Some(arg) = args.next() {
        assert_eq!(arg, "--host");
        let route = root.join("scripts/check-raster-route");
        fs::write(&route, host(fs::read_to_string(&route)?)?)?;
    }
    fs::write(path, source)
}

#[test]
fn missing_duplicate_and_repeated_markers_fail() {
    assert!(renderer(String::new()).is_err());
    let src = MARKERS.join("\n");
    assert!(renderer(src.repeat(2)).is_err());
    let patched = renderer(src).unwrap();
    assert_eq!(patched.matches(" += 1;").count(), 6);
    assert!(renderer(patched).is_err());
    assert!(host("wrong route".into()).is_err());
}
