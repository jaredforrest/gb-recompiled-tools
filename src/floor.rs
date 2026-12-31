//! Compare work on the emulation critical path. A duration includes stalls
//! and preemption. Do not add overlapping wall times from the second core.
use super::{PathBuf, Result, ensure, frames, fs, samples, trace};
use trace::{aligned, board, field};

#[derive(clap::Args)]
pub struct Options {
    #[arg(required = true, num_args = 4)]
    logs: Vec<PathBuf>,
    #[arg(long, default_value_t = 1)]
    first: usize,
    #[arg(long)]
    last: Option<usize>,
}

#[derive(Debug, PartialEq)]
struct Check {
    state: String,
    pixels: String,
    samples: u64,
}

fn checks(text: &str, stage: usize) -> Result<Vec<Check>> {
    let mut rows = Vec::new();
    for l in text.lines().filter(|l| l.starts_with("FLOOR ")) {
        ensure!(field(l, "stage")? == stage as u64, "wrong stage");
        ensure!(field(l, "row")? == (rows.len() + 1) as u64, "bad row");
        let digest = |key: &str| -> Result<String> {
            let value = l
                .split_whitespace()
                .find_map(|f| f.strip_prefix(key))
                .unwrap_or("");
            ensure!(
                value.len() == 8 && value.bytes().all(|b| b.is_ascii_hexdigit()),
                "bad digest"
            );
            Ok(value.to_owned())
        };
        rows.push(Check {
            state: digest("state=")?,
            pixels: digest("image=")?,
            samples: field(l, "samples")?,
        });
    }
    ensure!(
        !rows.is_empty() && rows.len() == trace::rows(text).count(),
        "missing checkpoints"
    );
    Ok(rows)
}

fn validate(a: &[Check], b: &[Check], stage: usize) -> Result<()> {
    ensure!(a.len() == b.len(), "route length mismatch");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        ensure!(
            x.state == y.state,
            "stage {stage} gameplay mismatch at row {}",
            i + 1
        );
        ensure!(
            stage < 3 || x.pixels == y.pixels,
            "stage {stage} pixel mismatch at row {}",
            i + 1
        );
        ensure!(
            stage < 4 || x.samples == y.samples,
            "sample count mismatch at row {}",
            i + 1
        );
    }
    Ok(())
}

fn summarize(stage: usize, frames: &[frames::Frame]) -> Result<String> {
    let mut work = frames.iter().map(|f| f.work).collect::<Vec<_>>();
    work.sort_unstable();
    let n = work.len();
    ensure!(n != 0, "empty frame range");
    let at = |p: usize| work[(n * p).div_ceil(100) - 1];
    let sum = work.iter().sum::<u64>();
    let misses = work.iter().filter(|&&v| v > 15000).count();
    let real = frames.iter().filter(|f| f.work as f64 > f.budget()).count();
    Ok(format!(
        "{stage},{n},{:.2},{},{},{},{},{},{}",
        sum as f64 / n as f64,
        at(50),
        at(95),
        at(99),
        at(100),
        misses,
        real
    ))
}

pub fn run(opts: Options) -> Result<()> {
    let mut previous: Option<(Vec<trace::Slice>, Vec<Check>)> = None;
    let mut results = vec![];
    let mut targets = Vec::new();
    for (index, path) in opts.logs.iter().enumerate() {
        let stage = index + 1;
        let text = fs::read_to_string(path)?;
        ensure!(text.lines().any(|l| l == "COMPLETE"), "incomplete run");
        let data = board(&text)?;
        let rows = checks(&text, stage)?;
        let ids: Vec<_> = samples::dual_packets(&text)?.iter().map(|r| r[0]).collect();
        ensure!(
            ids.last().copied().unwrap_or_default() as usize <= data.len(),
            "sample outside trace"
        );
        ensure!(stage == 1 || targets == ids, "different probe sites");
        targets = ids;
        if let Some((ref earlier, ref prior)) = previous {
            ensure!(aligned(earlier, &data), "guest timing mismatch");
            validate(prior, &rows, stage)?;
        }
        let frames = frames::frames(&data)?;
        let last = opts.last.unwrap_or(frames.len());
        ensure!(
            opts.first > 0 && opts.first <= last && last <= frames.len(),
            "invalid frame range"
        );
        results.push(summarize(stage, &frames[opts.first - 1..last])?);
        previous = Some((data, rows));
    }
    println!("stage,frames,mean_us,p50_us,p95_us,p99_us,max_us,over15,over_guest_budget");
    for row in results {
        println!("{row}");
    }
    Ok(())
}

#[test]
fn gameplay_always_matches_but_pixels_start_at_two() {
    let a = Check {
        state: "a".into(),
        pixels: "p".into(),
        samples: 0,
    };
    let mut b = Check {
        state: "a".into(),
        pixels: "q".into(),
        samples: 0,
    };
    let test = |x: &Check, n| validate(std::slice::from_ref(&a), std::slice::from_ref(x), n);
    assert!(test(&b, 2).is_ok());
    assert!(test(&b, 3).is_err());
    b.state = "b".into();
    assert!(test(&b, 2).is_err());
}

pub(super) fn matched_output(first: &str, second: &str) -> Result<()> {
    validate(&checks(first, 4)?, &checks(second, 4)?, 4)
}
