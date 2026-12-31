//! Standalone host tool. Check functional equivalence before comparing work.
use std::{env, fs, process::ExitCode};
struct Run {
    ticks: Vec<u64>,
    states: Vec<(usize, String)>,
}
fn read(s: &str) -> Result<Run, String> {
    let mut ticks = Vec::new();
    let mut states = Vec::new();
    let mut done = false;
    for line in s.lines() {
        let parts: Vec<_> = line.split_whitespace().collect();
        match parts.as_slice() {
            ["T", n, t] if !done && n.parse() == Ok(ticks.len() + 1) => {
                let count = t.parse::<u64>().map_err(|_| "bad counter")?;
                if !(1..=u32::MAX as u64).contains(&count) {
                    return Err("counter out of range".into());
                }
                ticks.push(count);
            }
            ["R", n, _, _, _, state, mono]
                if !done
                    && n.parse() == Ok(states.len() + 1)
                    && state.starts_with("state=")
                    && mono.starts_with("mono=") =>
            {
                if states.last().map_or(0, |x: &(usize, String)| x.0) == ticks.len() {
                    return Err("empty checkpoint".into());
                }
                states.push((ticks.len(), line.to_string()))
            }
            ["COMPLETE"] if !done => done = true,
            ["T" | "R" | "COMPLETE", ..] => {
                return Err(format!("malformed replay near slice {}", ticks.len()))
            }
            _ => (),
        }
    }
    if !done || states.last().map(|x| x.0) != Some(ticks.len()) {
        return Err("incomplete replay".into());
    }
    Ok(Run { ticks, states })
}
fn metrics(r: &Run) -> [u64; 3] {
    let mut v = r.ticks.clone();
    v.sort_unstable();
    [v.iter().sum(), v[v.len() * 99 / 100], v[v.len() - 1]]
}
fn validate(a: &Run, b: &Run) -> Result<(), String> {
    if a.ticks.len() != b.ticks.len() || a.states.len() != b.states.len() {
        return Err("different replay lengths".into());
    }
    for (i, (x, y)) in a.states.iter().zip(&b.states).enumerate() {
        if x != y {
            return Err(format!("state or audio mismatch at checkpoint {}", i + 1));
        }
    }
    Ok(())
}

fn ranges(a: &Run, b: &Run) -> Result<String, String> {
    use std::fmt::Write;
    validate(a, b)?;
    let mut csv = String::from(
        "checkpoint,first_slice,last_slice,baseline,candidate,delta,baseline_peak,candidate_peak\n",
    );
    let mut start = 0;
    for (index, &(end, _)) in a.states.iter().enumerate() {
        let stats = |run: &Run| -> Result<(u64, u64), String> {
            let part = &run.ticks[start..end];
            Ok((
                part.iter().sum(),
                *part.iter().max().ok_or("empty checkpoint")?,
            ))
        };
        let (old, old_peak) = stats(a)?;
        let (new, new_peak) = stats(b)?;
        let delta = i128::from(new) - i128::from(old);
        writeln!(
            csv,
            "{},{},{end},{old},{new},{delta},{old_peak},{new_peak}",
            index + 1,
            start + 1
        )
        .map_err(|err| err.to_string())?;
        start = end;
    }
    Ok(csv)
}

fn compare(a: &Run, b: &Run) -> Result<bool, String> {
    validate(a, b)?;
    println!(
        "{} slices and {} matching checkpoints",
        a.ticks.len(),
        a.states.len()
    );
    let mut pass = true;
    for ((x, y), label) in metrics(a)
        .into_iter()
        .zip(metrics(b))
        .zip(["total", "p99", "peak"])
    {
        println!(
            "{label} {x} -> {y} ({:+.3}%)",
            100.0 * (y as f64 / x as f64 - 1.0)
        );
        pass &= y <= x;
    }
    Ok(pass)
}
fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.len() != 2 && !(args.len() == 3 && args[2] == "--ranges") {
        eprintln!("usage: check control.log candidate.log [--ranges] or check --summary run.log");
        return ExitCode::from(2);
    }
    let load = |file: &str| {
        fs::read_to_string(file)
            .map_err(|e| e.to_string())
            .and_then(|s| read(&s))
    };
    // Independent measurements for correctness changes where old and new
    // guest timelines differ. This mode never certifies equivalence.
    if args[0] == "--summary" && args.len() == 2 {
        return match load(&args[1]) {
            Ok(run) => {
                let [total, p99, peak] = metrics(&run);
                println!(
                    "slices={} checkpoints={} total={total} p99={p99} peak={peak}",
                    run.ticks.len(),
                    run.states.len()
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(2)
            }
        };
    }
    match load(&args[0]).and_then(|a| {
        let b = load(&args[1])?;
        if args.len() == 3 {
            print!("{}", ranges(&a, &b)?);
            Ok(true)
        } else {
            compare(&a, &b)
        }
    }) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            eprintln!("simulated work regression");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const INPUT: &str = "T 1 10\nR 1 4 1 0000 state=aa mono=bb\nCOMPLETE\n";
    #[test]
    fn checkpoint_intervals() {
        let input = INPUT.replace(
            "COMPLETE",
            "T 2 20\nR 2 4 1 0000 state=aa mono=bb\nCOMPLETE",
        );
        let csv = ranges(
            &read(&input).unwrap(),
            &read(&input.replace("T 2 20", "T 2 17")).unwrap(),
        )
        .unwrap();
        assert!(csv.ends_with("2,2,2,20,17,-3,20,17\n"));
        assert!(read(&INPUT.replace("COMPLETE", "T 2 10\nCOMPLETE")).is_err());
        assert!(read(&input.replace("T 2 20", "")).is_err());
    }
    #[test]
    fn rejects_missing_data() {
        for part in ["COMPLETE", "T 1", "R 1"] {
            assert!(read(&INPUT.replace(part, "")).is_err())
        }
    }
    #[test]
    fn compares_state_and_work_separately() {
        let a = read(INPUT).unwrap();
        assert!(compare(&a, &a).unwrap());
        assert!(!compare(&a, &read(&INPUT.replace("10", "11")).unwrap()).unwrap());
        for part in ["aa", "bb"] {
            assert!(compare(&a, &read(&INPUT.replace(part, "cc")).unwrap()).is_err())
        }
    }
}
