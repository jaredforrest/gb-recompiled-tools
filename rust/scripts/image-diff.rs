//! Narrow diagnostic for unsigned ESP-IDF application images produced here.
//! Compare every payload byte, including flash constants outside executable sections.
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn sha(data: &[u8]) -> Result<String> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("sha256sum stdin unavailable")?
        .write_all(data)?;
    let result = child.wait_with_output()?;
    if !result.status.success() {
        return Err("sha256sum failed".into());
    }
    Ok(String::from_utf8(result.stdout)?[..64].to_string())
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn word(bytes: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*bytes.get(i..)?.first_chunk()?))
}
struct Image {
    bytes: Vec<u8>,
    base: u32,
    end: usize,
}
impl Image {
    fn read(elf: &Path) -> Result<Self> {
        let mut bytes = fs::read(elf.with_extension("bin"))?;
        let n = bytes.len();
        Self::validate_header(&bytes, elf)?;
        let base = word(&bytes, 24).ok_or("truncated image")?;
        let end = 32 + word(&bytes, 28).ok_or("truncated image")? as usize;
        let mut p = 24;
        let mut sum = 0xef;
        for _ in 0..bytes[1] {
            if p + 8 > n - 32 {
                return Err("missing segment".into());
            }
            let size = word(&bytes, p + 4).ok_or("truncated image")? as usize;
            p += 8;
            if p + size > n - 32 {
                return Err("truncated segment".into());
            }
            for b in &bytes[p..p + size] {
                sum ^= b;
            }
            p += size;
        }
        if end < 208 || (p + 1).next_multiple_of(16) != n - 32 || bytes[n - 33] != sum {
            return Err("unexpected size or checksum".into());
        }
        // These bytes were independently verified above.
        bytes[176..208].fill(0);
        bytes.truncate(n - 33);
        Ok(Self { bytes, base, end })
    }
    fn validate_header(bytes: &[u8], elf: &Path) -> Result<()> {
        let n = bytes.len();
        if n < 256
            || bytes[0] != 0xe9
            || bytes[1] == 0
            || bytes[23] != 1
            || word(bytes, 32) != Some(0xabcd5432)
        {
            return Err("expected an ESP-IDF image with appended digest".into());
        }
        if sha(&bytes[..n - 32])? != hex(&bytes[n - 32..])
            || sha(&fs::read(elf)?)? != hex(&bytes[176..208])
        {
            return Err("bad image digest or unmatched ELF".into());
        }
        Ok(())
    } // Rust panic location on 32-bit Xtensa is (path pointer, length, line, column).
    fn location(&self, i: usize) -> Option<&str> {
        if i < 216 || i + 8 > self.end {
            return None;
        }
        let offset = word(&self.bytes, i - 8)?.checked_sub(self.base)? as usize + 32;
        let len = word(&self.bytes, i - 4)? as usize;
        if offset + len > self.end
            || !(1..=255).contains(&len)
            || word(&self.bytes, i)? == 0
            || word(&self.bytes, i + 4)? == 0
        {
            return None;
        }
        let path = std::str::from_utf8(&self.bytes[offset..offset + len]).ok()?;
        (path.starts_with("src/guest/") && path.ends_with(".rs")).then_some(path)
    }
}
fn compare(a: &Image, b: &Image) -> Result<BTreeMap<String, usize>> {
    if a.bytes.len() != b.bytes.len() {
        return Err("image size changed".into());
    }
    let mut records = BTreeMap::new();
    for (k, (x, y)) in a.bytes.chunks(4).zip(b.bytes.chunks(4)).enumerate() {
        if x == y {
            continue;
        }
        let i = k * 4;
        match (a.location(i), b.location(i)) {
            (Some(path), Some(other)) if path == other => {
                *records.entry(path.to_owned()).or_default() += 1
            }
            _ => return Err(format!("unexplained payload difference at {i:#x}").into()),
        }
    }
    Ok(records)
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("expected two ELFs with adjacent .bin files".into());
    }
    let lines = compare(
        &Image::read(Path::new(&args[0]))?,
        &Image::read(Path::new(&args[1]))?,
    )?;
    println!("Verified image checksums and ELF digests. Source line differences {lines:?}");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn image() -> Image {
        let mut bytes = vec![0; 512];
        bytes[256..272].copy_from_slice(b"src/guest/ppu.rs");
        for (j, n) in [224u32, 16, 500, 13].iter().enumerate() {
            bytes[300 + j * 4..304 + j * 4].copy_from_slice(&n.to_le_bytes())
        }
        Image {
            bytes,
            base: 0,
            end: 512,
        }
    }
    #[test]
    fn source_line_only() {
        let a = image();
        let mut b = image();
        b.bytes[308] ^= 1;
        assert_eq!(compare(&a, &b).unwrap()["src/guest/ppu.rs"], 1);
        for offset in [0, 255, 260, 300, 304, 312, 511] {
            b.bytes[offset] ^= 1;
            assert!(compare(&a, &b).is_err());
            b.bytes[offset] ^= 1;
        }
    }
}
