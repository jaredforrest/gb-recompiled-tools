use super::{Path, Result, ensure, fs, geometry, trace};
use geometry::{METRICS, Row};
use trace::decimal;
fn timing(rows: &[&Row], before: bool) -> Result<String> {
    let mut work = vec![];
    let mut late = 0;
    let mut excess = 0;
    for row in rows {
        let f = if before {
            row.pair.before
        } else {
            row.pair.after
        };
        work.push(f.work);
        late += u64::from(f.work as f64 > f.budget());
        excess += f.work.saturating_sub(15000);
    }
    work.sort_unstable();
    let over = work.iter().filter(|n| **n > 15000).count();
    let n = work.len();
    let mean = work.iter().sum::<u64>() as f64 / n as f64;
    let mean = decimal(format!("{mean:.2}").parse()?);
    let p99 = work[(99 * n).div_ceil(100) - 1];
    let peak = work[n - 1];
    Ok(format!(
        "{over},{mean},{p99},{peak},{late},{}",
        decimal(excess as f64 / 1000.0)
    ))
}
fn summary(label: &str, rows: Vec<&Row>) -> Result<String> {
    let n = rows.len();
    ensure!(n > 0, "empty group {label}");
    let count = |pred: fn(&Row) -> bool| rows.iter().filter(|r| pred(r)).count();
    let targets = count(|r| r.target);
    let rescued = count(|r| r.target && r.pair.status == "recovered");
    let recovered = count(|r| r.pair.status == "recovered");
    let lost = count(|r| r.pair.status == "lost");
    let faster = count(|r| r.pair.saved() > 0);
    let mut saved = rows.iter().map(|r| r.pair.saved()).collect::<Vec<_>>();
    saved.sort_unstable();
    let median = if n.is_multiple_of(2) {
        decimal((saved[n / 2 - 1] + saved[n / 2]) as f64 / 2.0)
    } else {
        saved[n / 2].to_string()
    };
    let before = timing(&rows, true)?;
    let after = timing(&rows, false)?;
    Ok(format!(
        "{label},{n},{targets},{rescued},{recovered},{lost},{faster},{median},{before},{after}\r\n"
    ))
}
pub fn groups<'a>(root: &Path, rows: &[Row], scenes: impl Iterator<Item = &'a str>) -> Result<()> {
    let mut data =
        "group,count,targets,targets_recovered,recovered,new_misses,faster,median_saved_us"
            .to_string();
    for prefix in ["before", "after"] {
        for field in ["over", "mean", "p99", "peak", "guest_late", "excess_ms"] {
            data += &format!(",{prefix}_{field}");
        }
    }
    data += "\r\n";
    data += &summary("All", rows.iter().collect())?;
    data += &summary("Persistent", rows.iter().filter(|r| r.target).collect())?;
    data += &summary("Single", rows.iter().filter(|r| r.single()).collect())?;
    data += &summary(
        "Persistent dense",
        rows.iter()
            .filter(|r| r.target && r.probe[3] >= 96)
            .collect(),
    )?;
    for name in scenes {
        data += &summary(name, rows.iter().filter(|r| r.scene == name).collect())?;
    }
    fs::write(root.join("groups.csv"), data)?;
    Ok(())
}
fn counters(name: &str, rows: &[&Row]) -> String {
    let either = rows
        .iter()
        .filter(|r| r.counters[2] > 0 || r.counters[5] > 0)
        .count();
    let mut line = format!("{name},{},{either}", rows.len());
    for i in 0..METRICS.len() {
        let total = rows.iter().map(|r| r.counters[i]).sum::<u64>();
        let frames = rows.iter().filter(|r| r.counters[i] > 0).count();
        line += &format!(",{total},{frames}");
    }
    line + "\r\n"
}
pub fn coverage(root: &Path, rows: &[Row]) -> Result<()> {
    let mut data = "group,n,either".to_string();
    for metric in METRICS {
        data += &format!(",{metric},{metric}_frames");
    }
    data += "\r\n";
    let all = rows.iter().collect::<Vec<_>>();
    let targets = rows.iter().filter(|r| r.target).collect::<Vec<_>>();
    for (name, sample) in [("All", &all), ("Persistent", &targets)] {
        data += &counters(name, sample);
        let sum = |index: usize| sample.iter().map(|r| r.simulation[index]).sum::<u64>() as f64;
        ensure!(sum(0) > 0.0, "no simulation work");
        println!(
            "{name} simulated work change {:.3}%",
            (sum(1) / sum(0) - 1.0) * 100.0
        );
    }
    let lab = targets
        .iter()
        .copied()
        .filter(|r| r.scene.contains("lab"))
        .collect::<Vec<_>>();
    data += &counters("Lab persistent", &lab);
    data += &counters("Frame 5748", &[&rows[5747]]);
    fs::write(root.join("coverage.csv"), data)?;
    Ok(())
}
