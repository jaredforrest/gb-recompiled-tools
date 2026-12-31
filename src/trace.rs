//! Reconstruct measured board boundaries and independently matched host work.
use super::{Result, ensure, hex};
use anyhow::Context;

pub const DOTS: u64 = 4194304;
#[derive(Clone, Copy, Default)]
pub struct Slice {
    pub window: u64,
    pub ticks: u64,
    pub done: u64,
    pub work: u64,
    pub a: u64,
    pub b: u64,
}
impl Slice {
    pub fn key(&self) -> (u64, u64, u64) {
        (self.window, self.ticks, self.done)
    }
}
pub fn aligned(left: &[Slice], right: &[Slice]) -> bool {
    left.iter().map(Slice::key).eq(right.iter().map(Slice::key))
}
pub fn numbers<const N: usize>(line: &str) -> Result<[u64; N]> {
    let mut words = line.split_whitespace().skip(1);
    let mut values = [0; N];
    for slot in &mut values {
        *slot = words.next().context("missing numeric field")?.parse()?;
    }
    ensure!(words.next().is_none(), "extra numeric fields");
    Ok(values)
}
fn bytes(text: &str) -> Result<Vec<u8>> {
    let mut clocks = 0;
    for m in re!(r"(?m)^core_khz=(\d+)").captures_iter(text) {
        ensure!(
            (39600..=40400).contains(&m[1].parse::<u32>()?),
            "invalid clock"
        );
        clocks += 1;
    }
    ensure!(clocks >= 2, "missing clock");
    let mut buf = Vec::new();
    for m in re!(r"(?m)^TRACE (\d+) ([0-9a-f]+)$").captures_iter(text) {
        ensure!(
            m[1].parse::<usize>()?.checked_mul(16) == Some(buf.len()),
            "out of order trace"
        );
        ensure!(m[2].len().is_multiple_of(2), "partial byte");
        for pair in m[2].as_bytes().as_chunks::<2>().0 {
            buf.push(u8::from_str_radix(std::str::from_utf8(pair)?, 16)?);
        }
    }
    verify(text, &buf)?;
    Ok(buf)
}
fn verify(text: &str, buf: &[u8]) -> Result<()> {
    let mut sums = re!(r"(?m)^trace_crc=([a-f0-9]+) count=(\d+)$").captures_iter(text);
    let sum = sums.next().context("missing trace checksum")?;
    ensure!(
        sums.next().is_none()
            && sum[2].parse::<usize>()?.checked_mul(16) == Some(buf.len())
            && crc32fast::hash(buf) == hex(&sum[1])?,
        "incomplete or corrupt trace"
    );
    Ok(())
}
pub fn rows(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|s| s.starts_with("row="))
}
pub fn field(line: &str, key: &str) -> Result<u64> {
    let m = re!(r"(\w+)=(\d+)")
        .captures_iter(line)
        .find(|m| &m[1] == key)
        .with_context(|| format!("missing {key}"))?;
    Ok(m[2].parse()?)
}
fn row(window: u64, words: &[u8], line: &str) -> Result<Vec<Slice>> {
    let mut result = vec![];
    let mut sums = [0u64; 4];
    for item in words.as_chunks::<16>().0 {
        let mut fields = item
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .map(u64::from);
        let code = fields.next().unwrap();
        let ticks = code & 0x7fff_ffff;
        let done = code >> 31;
        let work = fields.next().unwrap();
        sums[0] += ticks;
        sums[1] += done;
        sums[2] = sums[2].max(work);
        sums[3] += u64::from(work * DOTS > ticks * 1_000_000);
        result.push(Slice {
            window,
            ticks,
            done,
            work,
            a: fields.next().unwrap(),
            b: fields.next().unwrap(),
        });
    }
    for (key, value) in ["cycles", "frames", "peak_us", "late"].iter().zip(sums) {
        ensure!(
            field(line, key)? == value,
            "inconsistent {key} in row {window}"
        );
    }
    Ok(result)
}
pub fn board(text: &str) -> Result<Vec<Slice>> {
    let bytes = bytes(text)?;
    let mut stream = vec![];
    for (i, line) in rows(text).enumerate() {
        let window = field(line, "row")?;
        let end = field(line, "slices").or_else(|_| field(line, "end"))? as usize;
        ensure!(
            window == i as u64 + 1 && stream.len() < end && end <= bytes.len() / 16,
            "bad row"
        );
        stream.extend(row(window, &bytes[stream.len() * 16..end * 16], line)?);
    }
    ensure!(stream.len() == bytes.len() / 16, "missing rows");
    Ok(stream)
}

pub fn probe(text: &str) -> impl Iterator<Item = Result<[u64; 5]>> {
    text.lines()
        .filter(|line| line.starts_with("F "))
        .map(numbers)
}
pub fn simulated(log: &str, host: &str) -> Result<Vec<Slice>> {
    let refs = |text: &&str| text.starts_with("R ");
    let mut checkpoints = log.lines().filter(refs).peekable();
    ensure!(
        log.lines().any(|s| s == "COMPLETE")
            && checkpoints.peek().is_some()
            && checkpoints.eq(host.lines().filter(refs)),
        "replay mismatch"
    );
    let mut samples = probe(host);
    let mut stream = vec![];
    let (mut window, mut cycles) = (0, 0);
    for line in log.lines() {
        if line.starts_with("T ") {
            let [index, work] = numbers(line)?;
            let [w, ticks, done, a, b] = samples.next().context("missing sample")??;
            ensure!(
                index == stream.len() as u64 + 1 && w == window + 1,
                "slice mismatch"
            );
            stream.push(Slice {
                window: w,
                ticks,
                done,
                work,
                a,
                b,
            });
            cycles += ticks;
        } else if line.starts_with("R ") {
            window += 1;
            let mut fields = line.split_whitespace().skip(1);
            for expected in [window, cycles] {
                ensure!(
                    fields.next() == Some(expected.to_string().as_str()),
                    "cycle mismatch"
                );
            }
            cycles = 0;
        }
    }
    ensure!(cycles == 0 && samples.next().is_none(), "extra slices");
    Ok(stream)
}
pub fn decimal(number: f64) -> String {
    serde_json::to_string(&number).unwrap()
}
