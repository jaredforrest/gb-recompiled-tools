use super::{PathBuf, Result, ensure, frames, fs, trace};
use frames::{Frame, frames};
use trace::{Slice, aligned, board, decimal, numbers, probe};

#[derive(clap::Args)]
pub struct Options {
    control: PathBuf,
    candidate: PathBuf,
    #[arg(long, default_value_t = 15000)]
    limit: u64,
    #[arg(long)]
    strict: bool,
    #[arg(long)]
    probe: Option<PathBuf>,
    #[arg(long)]
    require_all: bool,
}
pub const HEADER: &str = "frame,window,first,last,dots,budget_us,before_us,after_us,saved_us,\
            pack_before_us,pack_after_us,margin_us,status";
pub const PROFILE: &str = ",rom_fetches,distinct_sites,halt_dots,dirty_rows";
#[derive(Clone, Copy)]
pub struct Pair {
    pub before: Frame,
    pub after: Frame,
    pub status: &'static str,
    pub profile: Option<[u64; 4]>,
}
impl Pair {
    pub fn saved(&self) -> i64 {
        self.before.work as i64 - self.after.work as i64
    }
    pub fn csv(&self, limit: u64) -> String {
        let f = self.after;
        let mut row = format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{}",
            f.index,
            f.window,
            f.first,
            f.last,
            f.dots,
            decimal(f.budget()),
            self.before.work,
            f.work,
            self.saved(),
            decimal(self.before.pack()),
            decimal(f.pack()),
            i128::from(limit) - i128::from(f.work),
            self.status
        );
        if let Some([rom, sites, halt, dirty]) = self.profile {
            row += &format!(",{rom},{sites},{halt},{dirty}");
        }
        row
    }
}
fn add_profile(rows: &mut [Pair], text: &str, stream: &[Slice]) -> Result<()> {
    let samples = probe(text).collect::<Result<Vec<_>>>()?;
    ensure!(
        samples
            .iter()
            .map(|s| (s[0], s[1], s[2]))
            .eq(stream.iter().map(Slice::key)),
        "host boundaries differ"
    );
    let sites = text
        .lines()
        .filter(|s| s.starts_with("P "))
        .map(numbers)
        .collect::<Result<Vec<_>>>()?;
    ensure!(rows.len() == sites.len(), "site count differs");
    for (row, [rom, distinct]) in rows.iter_mut().zip(sites) {
        let group = &samples[row.after.first - 1..row.after.last];
        let halt = group.iter().map(|s| s[3]).sum();
        row.profile = Some([
            rom,
            distinct,
            halt,
            group.last().ok_or_else(|| anyhow::anyhow!("empty frame"))?[4],
        ]);
    }
    Ok(())
}
pub fn meets(work: u64, limit: u64, strict: bool) -> bool {
    work < limit || (!strict && work == limit)
}
pub fn compare(
    left: &[Slice],
    right: &[Slice],
    limit: u64,
    strict: bool,
    host: Option<&str>,
) -> Result<Vec<Pair>> {
    ensure!(limit > 0, "budget must be positive");
    ensure!(aligned(left, right), "guest boundaries differ");
    let mut rows = vec![];
    for (before, after) in frames(left)?.into_iter().zip(frames(right)?) {
        let status = match (
            meets(before.work, limit, strict),
            meets(after.work, limit, strict),
        ) {
            (true, true) => "held",
            (true, false) => "lost",
            (false, true) => "recovered",
            (false, false) => "over",
        };
        rows.push(Pair {
            before,
            after,
            status,
            profile: None,
        });
    }
    if let Some(text) = host {
        add_profile(&mut rows, text, right)?;
    }
    Ok(rows)
}
fn report(key: &str, rows: &[Pair], limit: u64, strict: bool, field: fn(&Pair) -> Frame) {
    let mut work = vec![];
    let (mut under, mut late, mut pack, mut normal, mut passed) = (0, 0, 0, 0, 0);
    for frame in rows.iter().map(field) {
        work.push(frame.work);
        let ok = usize::from(meets(frame.work, limit, strict));
        under += ok;
        late += usize::from(frame.work as f64 > frame.budget());
        pack += frame.a;
        if frame.first == frame.last {
            normal += 1;
            passed += ok;
        }
    }
    work.sort_unstable();
    let n = work.len();
    let pct = 100.0 * under as f64 / n as f64;
    let label = if strict { "below" } else { "at or below" };
    let avg = work.iter().sum::<u64>() as f64 / n as f64;
    let p99 = work[(n * 99).div_ceil(100) - 1];
    let peak = work[n - 1];
    let mean = pack as f64 / 40.0 / n as f64;
    eprintln!(
        "{key} {under}/{n} {label} {limit} us ({pct:.3}%), {late} guest misses, mean {avg:.2}, \
            p99 {p99}, peak {peak}, mean pack {mean:.2} us, single-slice {passed}/{normal}"
    );
}
pub fn run(options: Options) -> Result<()> {
    let Options {
        control,
        candidate,
        limit,
        strict,
        probe,
        require_all,
    } = options;
    let host = probe.map(fs::read_to_string).transpose()?;
    let left = board(&fs::read_to_string(control)?)?;
    let right = board(&fs::read_to_string(candidate)?)?;
    let rows = compare(&left, &right, limit, strict, host.as_deref())?;
    report("before", &rows, limit, strict, |r| r.before);
    report("after", &rows, limit, strict, |r| r.after);
    for name in ["held", "lost", "recovered", "over"] {
        eprintln!(
            "{name} {}",
            rows.iter().filter(|r| r.status == name).count()
        );
    }
    println!("{HEADER}{}\r", if host.is_some() { PROFILE } else { "" });
    for row in &rows {
        println!("{}\r", row.csv(limit));
    }
    let mut missed: Vec<_> = rows
        .iter()
        .filter(|r| !meets(r.after.work, limit, strict))
        .collect();
    missed.sort_by_key(|r| std::cmp::Reverse(r.after.work));
    if let Some(row) = missed.first() {
        let f = row.after;
        eprintln!(
            "{} misses, worst frame {} took {} us across {} slices",
            missed.len(),
            f.index,
            f.work,
            f.last - f.first + 1
        );
        ensure!(!require_all, "candidate missed the selected deadline");
    }
    Ok(())
}
