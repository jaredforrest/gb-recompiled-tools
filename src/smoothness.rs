//! Assess work bursts independently of the firmware's pacing sleeps and rebase.
//! Carry only unfinished work. Earlier slack cannot pay for a future stall.
use super::{PathBuf, Result, ensure, frames, fs, trace};
use trace::{DOTS, Slice, aligned, board};

#[derive(clap::Args)]
pub struct Options {
    #[arg(required = true)]
    logs: Vec<PathBuf>,
    /// Print the complete timeline instead of a summary per capture.
    #[arg(long)]
    timeline: bool,
}

#[derive(Default)]
struct Summary {
    over15: usize,
    over20: usize,
    multi: usize,
    multi20: usize,
    adjacent15: usize,
    adjacent20: usize,
    adjacent_late: usize,
    longest: usize,
    gap20: usize,
    peak: u128,
    peak_frame: usize,
    carried: usize,
}

// Units are microseconds multiplied by the guest dot clock. No rounding
// until export. Keep the worst unfinished work inside an LCD transition.
fn advance(mut pending: u128, slices: &[Slice]) -> (u128, u128) {
    let mut peak = 0;
    for s in slices {
        pending = (pending + u128::from(s.work) * u128::from(DOTS))
            .saturating_sub(u128::from(s.ticks) * 1_000_000);
        peak = peak.max(pending);
    }
    (pending, peak)
}

fn micros(n: u128) -> f64 {
    n as f64 / DOTS as f64
}

fn analyze(
    stream: &[Slice],
    mut visit: impl FnMut(&frames::Frame, u128, u128, usize),
) -> Result<Summary> {
    let mut stats = Summary::default();
    let (mut prev, mut prev_late, mut run, mut pending) = (0, false, 0, 0);
    for f in frames::frames(stream)? {
        let multi = f.first != f.last;
        let late = u128::from(f.work) * u128::from(DOTS) > u128::from(f.dots) * 1_000_000;
        stats.multi += usize::from(multi);
        stats.multi20 += usize::from(multi && f.work > 20_000);
        stats.over15 += usize::from(f.work > 15_000);
        stats.over20 += usize::from(!multi && f.work > 20_000);
        stats.gap20 += usize::from(f.index > 1 && !multi && f.b > 20_000);
        // Adjacent pairs overlap. A transition separates ordinary runs.
        if !multi && f.work > 15_000 {
            run += 1;
            stats.adjacent15 += usize::from(run > 1);
            stats.adjacent20 += usize::from(prev > 20_000 && f.work > 20_000);
            stats.longest = stats.longest.max(run);
        } else {
            run = 0;
        }
        prev = if multi { 0 } else { f.work };
        stats.adjacent_late += usize::from(!multi && prev_late && late);
        prev_late = !multi && late;
        let (end, peak) = advance(pending, &stream[f.first - 1..f.last]);
        if peak > stats.peak {
            stats.peak = peak;
            stats.peak_frame = f.index;
        }
        stats.carried += usize::from(pending > 0 && end > 0);
        pending = end;
        visit(&f, end, peak, run);
    }
    Ok(stats)
}

fn read_logs(paths: Vec<PathBuf>) -> Result<Vec<(String, Vec<Slice>)>> {
    let mut logs: Vec<(String, Vec<Slice>)> = Vec::new();
    for path in paths {
        let stream = board(&fs::read_to_string(&path)?)?;
        if let Some((_, reference)) = logs.first() {
            ensure!(aligned(reference, &stream), "different replay boundaries");
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("trace")
            .replace('"', "\"\"");
        logs.push((name, stream));
    }
    Ok(logs)
}
pub fn run(opts: Options) -> Result<()> {
    let logs = read_logs(opts.logs)?;
    if opts.timeline {
        println!(
            "build,frame,window,slices,work_us,budget_us,gap_us,pack_us,backlog_us,peak_us,run15"
        );
    } else {
        println!(
            "build,frames,over15,ordinary_over20,multi,multi_over20,pairs15,pairs20,pairs_late,\
            longest15,peak_backlog_us,peak_frame,carried_frames,ordinary_gaps_over20"
        );
    }
    for (name, stream) in logs {
        let s = analyze(&stream, |f, end, peak, run| {
            if opts.timeline {
                println!(
                    "\"{name}\",{},{},{},{},{:.3},{},{:.3},{:.3},{:.3},{}",
                    f.index,
                    f.window,
                    f.last - f.first + 1,
                    f.work,
                    f.budget(),
                    f.b,
                    f.pack(),
                    micros(end),
                    micros(peak),
                    run
                );
            }
        })?;
        if !opts.timeline {
            println!(
                "\"{name}\",{},{},{},{},{},{},{},{},{},{:.3},{},{},{}",
                stream.iter().filter(|s| s.done == 1).count(),
                s.over15,
                s.over20,
                s.multi,
                s.multi20,
                s.adjacent15,
                s.adjacent20,
                s.adjacent_late,
                s.longest,
                micros(s.peak),
                s.peak_frame,
                s.carried,
                s.gap20
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(work: u64) -> Slice {
        Slice {
            ticks: 70224,
            done: 1,
            work,
            ..Default::default()
        }
    }
    #[test]
    fn slack_expires_but_debt_carries_across_a_short_frame() {
        let samples = [
            sample(8000),
            sample(24000),
            sample(14000),
            sample(21000),
            sample(4000),
        ];
        let mut ends = vec![];
        let s = analyze(&samples, |_, end, _, _| ends.push(micros(end))).unwrap();
        assert_eq!(ends[0], 0.);
        assert!(ends[1] > 7200. && ends[2] > 4400.);
        assert_eq!(s.peak_frame, 4);
        assert_eq!(s.adjacent15, 0);
        assert_eq!(s.carried, 2);
        assert_eq!(ends[4], 0.);
    }
    #[test]
    fn strict_thresholds_overlaps_and_transitions() {
        let mut samples = [
            sample(15000),
            sample(20000),
            sample(21000),
            sample(22000),
            sample(8000),
            sample(19000),
            sample(25000),
        ];
        samples[4].done = 0;
        let s = analyze(&samples, |_, _, _, _| {}).unwrap();
        assert_eq!((s.over15, s.over20, s.multi20), (5, 3, 1));
        assert_eq!((s.adjacent15, s.adjacent20, s.longest), (2, 1, 3));
    }
}
