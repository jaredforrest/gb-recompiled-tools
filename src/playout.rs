//! Recover delivery delay without resetting the guest clock at scene changes.
use super::{Path, PathBuf, Result, ensure, fs, trace};
use anyhow::Context;
use trace::{DOTS, Slice, field};

#[derive(clap::Args)]
pub struct Options {
    baseline: PathBuf,
    candidate: PathBuf,
    #[arg(long, default_value_t = 1)]
    first: u64,
    #[arg(long)]
    last: Option<u64>,
}

struct Capture {
    data: Vec<Slice>,
    delay: Vec<i64>,
    budget: i64,
}

fn delays(data: &[Slice], report: &str) -> Result<Vec<i64>> {
    let mut dots = 0;
    let mut elapsed = 0;
    let mut delay = Vec::with_capacity(data.len());
    for s in data {
        dots += s.ticks;
        elapsed += s.b;
        delay.push(elapsed as i64 - (dots * 1_000_000 / DOTS) as i64);
    }
    // The first gap excludes setup between the epoch and the first sample.
    let peak = *delay.iter().max().context("empty trace")?;
    let offset = i64::try_from(field(report, "peak_us")?)? - peak;
    let budget = i64::try_from(field(report, "video_us")?)?;
    for d in &mut delay {
        *d += offset;
    }
    let late = delay.iter().filter(|&&d| d > budget).count();
    ensure!(
        late as u64 == field(report, "late_slices")?,
        "late count mismatch"
    );
    Ok(delay)
}

fn read(path: &Path) -> Result<Capture> {
    let text = fs::read_to_string(path)?;
    let data = trace::board(&text)?;
    let mut reports = text.lines().filter(|l| l.starts_with("PLAYOUT "));
    let report = reports.next().context("missing playout report")?;
    ensure!(reports.next().is_none(), "multiple reports");
    Ok(Capture {
        delay: delays(&data, report)?,
        budget: i64::try_from(field(report, "video_us")?)?,
        data,
    })
}

fn summarize(name: &str, c: &Capture, first: u64, last: u64) {
    let rows = c
        .data
        .iter()
        .zip(&c.delay)
        .filter(|(s, _)| (first..=last).contains(&s.window));
    let (mut work, mut elapsed, mut peak, mut peak_work) = (0, 0, i64::MIN, 0);
    let (mut count, mut late, mut long, mut severe) = (0, 0, 0, 0);
    for (s, &delay) in rows {
        count += 1;
        work += s.work;
        elapsed += s.b;
        peak = peak.max(delay);
        peak_work = peak_work.max(s.work);
        late += u64::from(delay > c.budget);
        long += u64::from(s.work > 20_000);
        severe += u64::from(s.work > 100_000);
    }
    println!("{name},{count},{work},{elapsed},{peak_work},{long},{severe},{late},{peak}");
}

pub fn run(opts: Options) -> Result<()> {
    let a = read(&opts.baseline)?;
    let b = read(&opts.candidate)?;
    ensure!(
        trace::aligned(&a.data, &b.data) && a.budget == b.budget,
        "different routes or budgets"
    );
    let end = a.data.last().context("no rows")?.window;
    let last = opts.last.unwrap_or(end);
    ensure!(
        opts.first > 0 && opts.first <= last && last <= end,
        "invalid row range"
    );
    println!("run,slices,work_us,elapsed_us,max_work_us,over20,over100,late_slices,peak_delay_us");
    summarize("baseline", &a, opts.first, last);
    summarize("candidate", &b, opts.first, last);
    Ok(())
}

#[test]
fn accumulated_delay_includes_startup_and_catchup() {
    let s = Slice {
        ticks: DOTS / 64,
        b: 15625,
        ..Default::default()
    };
    let data = [s, Slice { b: 15725, ..s }, Slice { b: 15525, ..s }];
    let report = "PLAYOUT video_us=10 peak_us=110 late_slices=1";
    assert_eq!(delays(&data, report).unwrap(), [10, 110, 10]);
    assert!(delays(&data, &report.replace("slices=1", "slices=2")).is_err());
}
