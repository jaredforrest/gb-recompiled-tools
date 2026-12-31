use super::{fs, tool, Function, Image, Result};
fn code_sections(path: &str) -> Result<Vec<(usize, usize, usize)>> {
    let mut sections = vec![];
    let hex = |n: &str| usize::from_str_radix(n, 16);
    let description = tool("objdump", &["-h", path])?;
    let lines: Vec<_> = description.lines().collect();
    for pair in lines.windows(2) {
        if pair[1].contains("CODE") && pair[1].contains("LOAD") {
            let fields: Vec<_> = pair[0].split_whitespace().collect();
            if let [_, _, size, addr, _, offset, ..] = fields.as_slice() {
                sections.push((hex(addr)?, hex(size)?, hex(offset)?));
            }
        }
    }
    Ok(sections)
}
pub(super) fn load(path: &str) -> Result<Image> {
    let file = fs::read(path)?;
    validate_header(&file)?;
    let hex = |n: &str| usize::from_str_radix(n, 16);
    let sections = code_sections(path)?;
    let mut result = Image::new();
    for line in tool("nm", &["-S", "--defined-only", path])?.lines() {
        let cols: Vec<_> = line.split_whitespace().collect();
        let [address, size, "T" | "t", name] = cols.as_slice() else {
            continue;
        };
        if !(name.starts_with("body_") || name.starts_with("native_")) {
            continue;
        }
        let addr = hex(address)?;
        let size = hex(size)?;
        let &(base, _, offset) = sections
            .iter()
            .find(|&&(base, len, _)| addr >= base && addr + size <= base + len)
            .ok_or("outside code section")?;
        let start = offset + (addr - base);
        let code = file
            .get(start..start + size)
            .ok_or("truncated image")?
            .to_vec();
        if size == 0
            || result
                .insert(name.to_string(), Function { addr, code })
                .is_some()
        {
            return Err(format!("zero size or duplicate {name}").into());
        }
    }
    if !result.keys().any(|k| k.starts_with("body_")) {
        return Err("no function symbols, use an unstripped function build".into());
    }
    Ok(result)
}
fn validate_header(file: &[u8]) -> Result<()> {
    if file.get(..6) != Some(b"\x7fELF\x01\x01") || file.get(18..20) != Some(&[94, 0]) {
        return Err("expected little-endian Xtensa ELF32".into());
    }
    Ok(())
}
