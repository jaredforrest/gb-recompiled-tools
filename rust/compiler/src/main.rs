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
        ["discover",rom,symbols,out,more @ ..] if more.len()<=1=>{let counts=more.first().map(fs::read_to_string).transpose()?;let map=gb_static::pages::discover::trained(&fs::read(rom)?,&fs::read_to_string(symbols)?,counts.as_deref())?;fs::write(out,map)?;},
        ["functions", rom, map, counts, path, asm, extra @ ..] if matches!(extra.len(),0|1|3) => {
            let mode=extra.first().copied().unwrap_or("standard").parse()?;
            let bytes = fs::read(rom)?;
            let map = fs::read_to_string(map)?;
            let counts = fs::read_to_string(counts)?;
            let (code, n, native) = match extra {
                ["resident", path, limit] => gb_static::pages::functions::generate_profiled(
                    &bytes, &map, &counts, &fs::read_to_string(path)?, limit.parse()?
                )?,
                [_,_,_] => return Err("WRAM profiles require resident mode".into()),
                _ => gb_static::pages::functions::generate_with_mode(&bytes,&map,&counts,mode)?,
            };
            eprintln!("{n} sites, {} functions", code.lines().filter(|s|s.contains("#[no_mangle]")&&s.contains("fn body_")).count());
            fs::write(path, code)?;
            fs::write(asm, native)?;
        }
        ["image"] => stage::image()?,
        ["profile",rom,counts,limit,path,extra @ ..] if extra.len()<=2=>{
            let bytes=fs::read(rom)?;
            if !(32768..=8*1024*1024).contains(&bytes.len()) || !bytes.len().is_multiple_of(16384) || bytes[0x143]==0xc0{return Err("expected a complete DMG ROM".into())}
            let graph=gb_static::pages::select(&bytes,&fs::read_to_string(counts)?,limit.parse()?)?;
            let (source,n)=if let [asm,options @ ..]=extra{
                use gb_static::pages::Policy;
                let policy=match options{["--train"]=>Policy::Train,[report]=>Policy::measured(&fs::read_to_string(report)?)?,_=>Policy::All};
                let (code,n,assembly)=gb_static::pages::native(&bytes,&graph,&fs::read_to_string(counts)?,&policy)?;
                fs::write(asm,assembly)?;
                (code,n)
            }else{gb_static::pages::generate(&bytes,&graph)};
            eprintln!("{n}/{} sites compiled",graph.len());
            let template=include_str!("cartridge.rs.in").replace("ROM_BYTES",&bytes.len().to_string());
            fs::write(path,template+&source)?;
        }
        ["compile", rom, path, more @ ..] if more.len() <= 1 => {
            let mut roots = [0x40, 0x48, 0x50, 0x58, 0x60, 0x100].map(|pc| Site { bank: 0, pc }).to_vec();
            let bytes = fs::read(rom)?;
            if !(32768..=8*1024*1024).contains(&bytes.len()) || !bytes.len().is_multiple_of(16384) || bytes[0x143] == 0xc0 {
                return Err("expected a complete DMG ROM".into());
            }
            if let [file] = more {
                let entries=fs::read_to_string(file)?;
                for (index,line) in entries.lines().enumerate(){
                    let line=line.split(';').next().unwrap_or_default().trim();
                    if line.is_empty(){continue}
                    let site = parse_site(line).filter(|s|s.decode(&bytes).is_some())
                        .ok_or_else(||format!("invalid ROM entry at {file} line {}",index+1))?;
                    roots.push(site);
                }
            }
            let graph = reachable(&bytes, roots);
            let (source, n) = emit(graph.values().copied());
            eprintln!("{n}/{} sites compiled", graph.len());
            let template =
                include_str!("cartridge.rs.in").replace("ROM_BYTES", &bytes.len().to_string());
            fs::write(path, template + &source)?;
        }
        _ => return Err("usage: gb-static compile ROM OUT.rs [ROOTS] | profile ROM COUNTS LIMIT OUT.rs [OUT.S [--train | REPORT]] | discover ROM CODE.sym MAP [COUNTS] | functions ROM MAP COUNTS OUT.rs OUT.S [MODE] | image".into()),
    }
    Ok(())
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
