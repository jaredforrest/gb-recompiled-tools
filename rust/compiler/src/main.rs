const USAGE:&str="usage: gb-static compile ROM OUT.rs [ROOTS] | profile ROM COUNTS LIMIT OUT.rs [OUT.S \
    [--train | REPORT]] | symbols ROM COUNTS | discover ROM CODE.sym|--auto MAP [COUNTS] | functions ROM \
    MAP COUNTS OUT.rs OUT.S [MODE] | image";
mod stage;
use gb_static::{emit, reachable, Site};
use std::{env, error::Error, fs};
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["symbols", rom, counts] => symbols(rom, counts)?,
        ["discover", rom, symbols, out, more @ ..] if more.len() <= 1 => {
            discover(rom, symbols, out, more)?
        }
        ["functions", rom, map, counts, path, asm, extra @ ..]
            if matches!(extra.len(), 0 | 1 | 3) =>
        {
            functions(rom, map, counts, (path, asm), extra)?
        }
        ["image"] => stage::image()?,
        ["profile", rom, counts, limit, path, extra @ ..] if extra.len() <= 2 => {
            profile(rom, counts, limit, path, extra)?
        }
        ["compile", rom, path, more @ ..] if more.len() <= 1 => compile(rom, path, more)?,
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

// Emit banked code entries only. Local labels and data would impose
// artificial function boundaries when this file is read by discover.
fn symbols(rom: &str, counts: &str) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(rom)?;
    let rows = fs::read_to_string(counts)?;
    let entries = gb_static::pages::discover::sampled_symbols(&bytes, &rows)?;
    gb_static::pages::discover::trained(&bytes, &entries, Some(&rows))?;
    for entry in entries.lines() {
        println!("{entry} Entry_{}", entry.replace(':', "_"));
    }
    Ok(())
}

fn discover(rom: &str, symbols: &str, out: &str, more: &[&str]) -> Result<(), Box<dyn Error>> {
    let counts = more.first().map(fs::read_to_string).transpose()?;
    let rom = fs::read(rom)?;
    let entries = if symbols == "--auto" {
        gb_static::pages::discover::sampled_symbols(
            &rom,
            counts.as_deref().ok_or("--auto requires site counts")?,
        )?
    } else {
        fs::read_to_string(symbols)?
    };
    let map = gb_static::pages::discover::trained(&rom, &entries, counts.as_deref())?;
    fs::write(out, map)?;
    Ok(())
}
fn functions(
    rom: &str,
    map: &str,
    counts: &str,
    (path, asm): (&str, &str),
    extra: &[&str],
) -> Result<(), Box<dyn Error>> {
    let mode = extra.first().copied().unwrap_or("standard").parse()?;
    let bytes = fs::read(rom)?;
    let map = fs::read_to_string(map)?;
    let counts = fs::read_to_string(counts)?;
    let (code, n, native) = match extra {
        ["resident", path, limit] => gb_static::pages::functions::generate_profiled(
            &bytes,
            &map,
            &counts,
            &fs::read_to_string(path)?,
            limit.parse()?,
        )?,
        [_, _, _] => return Err("WRAM profiles require resident mode".into()),
        _ => gb_static::pages::functions::generate_with_mode(&bytes, &map, &counts, mode)?,
    };
    eprintln!(
        "{n} sites, {} functions",
        code.lines()
            .filter(|s| s.contains("#[no_mangle]") && s.contains("fn body_"))
            .count()
    );
    fs::write(path, code)?;
    fs::write(asm, native)?;

    Ok(())
}
fn profile(
    rom: &str,
    counts: &str,
    limit: &str,
    path: &str,
    extra: &[&str],
) -> Result<(), Box<dyn Error>> {
    let bytes = read_rom(rom)?;
    let graph = gb_static::pages::select(&bytes, &fs::read_to_string(counts)?, limit.parse()?)?;
    let (source, n) = if let [asm, options @ ..] = extra {
        use gb_static::pages::Policy;
        let policy = match options {
            ["--train"] => Policy::Train,
            [report] => Policy::measured(&fs::read_to_string(report)?)?,
            _ => Policy::All,
        };
        let (code, n, assembly) =
            gb_static::pages::native(&bytes, &graph, &fs::read_to_string(counts)?, &policy)?;
        fs::write(asm, assembly)?;
        (code, n)
    } else {
        gb_static::pages::generate(&bytes, &graph)
    };
    eprintln!("{n}/{} sites compiled", graph.len());
    let template = gb_static::cartridge_template(bytes.len());
    fs::write(path, template + &source)?;

    Ok(())
}
fn compile(rom: &str, path: &str, more: &[&str]) -> Result<(), Box<dyn Error>> {
    let mut roots = [0x40, 0x48, 0x50, 0x58, 0x60, 0x100]
        .map(|pc| Site { bank: 0, pc })
        .to_vec();
    let bytes = read_rom(rom)?;
    if let [file] = more {
        let entries = fs::read_to_string(file)?;
        for (index, line) in entries.lines().enumerate() {
            let line = line.split(';').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            let site = parse_site(line)
                .filter(|s| s.decode(&bytes).is_some())
                .ok_or_else(|| format!("invalid ROM entry at {file} line {}", index + 1))?;
            roots.push(site);
        }
    }
    let graph = reachable(&bytes, roots);
    let (source, n) = emit(graph.values().copied());
    eprintln!("{n}/{} sites compiled", graph.len());
    let template = gb_static::cartridge_template(bytes.len());
    fs::write(path, template + &source)?;

    Ok(())
}
fn read_rom(rom: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let bytes = fs::read(rom)?;
    if !(32768..=8 * 1024 * 1024).contains(&bytes.len())
        || !bytes.len().is_multiple_of(16384)
        || bytes[0x143] == 0xc0
    {
        return Err("expected a complete DMG ROM".into());
    }
    Ok(bytes)
}
fn parse_site(line: &str) -> Option<Site> {
    let (bank, pc) = line.split_whitespace().next()?.split_once(':')?;
    Some(Site {
        bank: u16::from_str_radix(bank, 16).ok()?,
        pc: u16::from_str_radix(pc, 16).ok()?,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn symbol_format() {
        assert_eq!(
            parse_site("0a:4001 Entry"),
            Some(Site {
                bank: 10,
                pc: 0x4001
            })
        );
        assert_eq!(parse_site("04:10000"), None);
        assert_eq!(parse_site("04 4001"), None);
    }
}
