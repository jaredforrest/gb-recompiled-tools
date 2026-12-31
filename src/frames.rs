use super::{Path, Result, ensure, fs, trace};
use trace::{DOTS, Slice, aligned, board, decimal, field, rows, simulated};
#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub index: usize,
    pub window: u64,
    pub first: usize,
    pub last: usize,
    pub dots: u64,
    pub work: u64,
    pub a: u64,
    pub b: u64,
}
impl Frame {
    pub fn budget(&self) -> f64 {
        self.dots as f64 * 1e6 / DOTS as f64
    }
    pub fn pack(&self) -> f64 {
        self.a as f64 / 40.0
    }
    fn ratio(&self) -> f64 {
        self.work as f64 / self.budget()
    }
    pub fn band(&self) -> &'static str {
        match self.ratio() {
            n if n >= 1.3 => "severe",
            n if n > 1.0 => "late",
            n if n >= 0.9 => "near",
            _ => "ok",
        }
    }
}
pub fn frames(stream: &[Slice]) -> Result<Vec<Frame>> {
    let mut result = vec![];
    let mut f = Frame {
        first: 1,
        ..Default::default()
    };
    for (i, s) in stream.iter().enumerate() {
        ensure!(s.ticks > 0 && s.work > 0 && s.done <= 1, "invalid sample");
        f.dots += s.ticks;
        f.work += s.work;
        f.a += s.a;
        f.b += s.b;
        if s.done == 1 {
            f.window = s.window;
            f.index = result.len() + 1;
            f.last = i + 1;
            result.push(f);
            f = Frame {
                first: i + 2,
                ..Default::default()
            };
        }
    }
    ensure!(
        !result.is_empty() && f.dots == 0,
        "no frames or unfinished frame"
    );
    Ok(result)
}
fn rounded(n: f64, precision: usize) -> String {
    let mut s = format!("{n:.precision$}");
    while s.ends_with('0') && !s.ends_with(".0") {
        s.pop();
    }
    s
}
pub fn export(log: &Path, host: Option<&Path>) -> Result<()> {
    let text = fs::read_to_string(log)?;
    let (stream, columns) = if let Some(path) = host {
        (
            simulated(&text, &fs::read_to_string(path)?)?,
            "sim_work,work_per_70224,host_halt_dots,host_dirty_rows",
        )
    } else {
        (
            board(&text)?,
            "budget_us,work_us,pack_us,gap_us,margin_us,percent,band",
        )
    };
    let records = frames(&stream)?;
    println!("frame,window,first_slice,last_slice,dots,{columns}\r");
    for f in records {
        print!(
            "{},{},{},{},{},",
            f.index, f.window, f.first, f.last, f.dots
        );
        if host.is_some() {
            println!(
                "{},{},{},{}\r",
                f.work,
                rounded(f.work as f64 * 70224.0 / f.dots as f64, 3),
                f.a,
                f.b
            );
        } else {
            println!(
                "{},{},{},{},{},{},{}\r",
                decimal(f.budget()),
                f.work,
                decimal(f.pack()),
                f.b,
                decimal(f.budget() - f.work as f64),
                rounded(100.0 * f.ratio(), 4),
                f.band()
            );
        }
    }
    Ok(())
}
#[derive(Default, Clone, Copy)]
pub struct Cache {
    pub misses: u64,
    pub accesses: u64,
    pub frames: u64,
    pub over: u64,
    pub work: u64,
}
impl Cache {
    fn csv(&self) -> String {
        format!(
            "{},{},{},{},{}",
            self.misses, self.accesses, self.frames, self.over, self.work
        )
    }
}
pub fn windows(text: &str, stream: &[Slice]) -> Result<Vec<Cache>> {
    let mut result = vec![];
    for line in rows(text) {
        if field(line, "slices")? > stream.len() as u64 {
            break;
        }
        let misses = field(line, "imiss")?;
        let accesses = field(line, "ibus")?;
        ensure!(accesses > 0 && misses <= accesses, "invalid cache counters");
        result.push(Cache {
            misses,
            accesses,
            ..Default::default()
        });
    }
    for f in frames(stream)? {
        let row = result
            .get_mut(f.window as usize - 1)
            .ok_or_else(|| anyhow::anyhow!("prefix ends mid-window"))?;
        row.frames += 1;
        row.over += u64::from(f.work > 15000);
        row.work += f.work;
    }
    Ok(result)
}
pub fn cache(control: &Path, candidate: &Path) -> Result<()> {
    let left = fs::read_to_string(control)?;
    let right = fs::read_to_string(candidate)?;
    let before = board(&left)?;
    let after = board(&right)?;
    ensure!(
        after.len() >= before.len() && aligned(&before, &after[..before.len()]),
        "guest boundaries differ"
    );
    let a = windows(&left, &before)?;
    let b = windows(&right, &after[..before.len()])?;
    println!(
        "window,before_misses,before_accesses,before_frames,before_over15,before_work_us,\
            after_misses,after_accesses,after_frames,after_over15,after_work_us\r"
    );
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        println!("{},{},{}\r", i + 1, x.csv(), y.csv());
    }
    for rows in [a, b] {
        let mut t = Cache::default();
        for r in rows {
            t.misses += r.misses;
            t.accesses += r.accesses;
            t.frames += r.frames;
            t.over += r.over;
            t.work += r.work;
        }
        eprintln!(
            "{{'misses': {}, 'accesses': {}, 'frames': {}, 'over15': {}, 'work_us': {}}} miss rate {:.4}%",
            t.misses,
            t.accesses,
            t.frames,
            t.over,
            t.work,
            100.0 * t.misses as f64 / t.accesses as f64
        );
    }
    Ok(())
}
