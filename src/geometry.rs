//! Regenerate the fixed InkBoy geometry experiment from local trace files.
use super::{Path, Result, deadlines, ensure, frames, fs, stats, trace};
use anyhow::Context;
use deadlines::{HEADER, PROFILE, Pair};
use std::collections::HashSet;
use trace::{Slice, aligned, board};
pub const METRICS: [&str; 6] = [
    "complete_calls",
    "timing_calculated",
    "timing_reused",
    "partial_calls",
    "partial_hits",
    "bulk_last",
];
pub struct Row<'a> {
    pub pair: Pair,
    pub target: bool,
    pub scene: &'a str,
    pub probe: [u64; 4],
    pub counters: [u64; 6],
    pub simulation: [u64; 2],
}
impl Row<'_> {
    pub fn single(&self) -> bool {
        self.pair.after.first == self.pair.after.last
    }
    fn dashboard(&self) -> serde_json::Value {
        let p = self.pair;
        serde_json::json!([
            p.after.index,
            self.scene,
            u8::from(self.target),
            u8::from(self.single()),
            self.probe[3],
            self.probe[1],
            p.before.work,
            p.after.work,
            p.saved(),
            p.status,
            p.after.pack()
        ])
    }
    fn csv(&self) -> String {
        format!(
            "{},{},{},{}",
            self.pair.csv(15000),
            u8::from(self.target),
            u8::from(self.single()),
            self.scene
        )
    }
}
fn capture(root: &Path, name: &str) -> Result<Vec<Slice>> {
    board(&fs::read_to_string(root.join(format!("{name}.trace")))?)
}
// Fix the target population before reading the candidate.
fn targets(root: &Path, baseline: &[Slice]) -> Result<HashSet<usize>> {
    ensure!(baseline.len() == 26426, "unexpected route");
    let mut common: HashSet<_> = (1..=baseline.len()).collect();
    for name in ["spans", "mc", "mix", "cm", "solo"] {
        let run = capture(root, name)?;
        ensure!(aligned(baseline, &run), "unpaired historical capture");
        common = frames::frames(&run)?
            .into_iter()
            .filter(|f| f.work > 15000 && common.contains(&f.index))
            .map(|f| f.index)
            .collect();
    }
    ensure!(common.len() == 1302, "target set changed");
    Ok(common)
}
fn table<const N: usize>(path: &Path, header: bool) -> Result<Vec<[u64; N]>> {
    let mut rows = vec![];
    for line in fs::read_to_string(path)?.lines().skip(usize::from(header)) {
        let mut fields = line.split(',');
        let mut row = [0; N];
        for slot in &mut row {
            *slot = fields.next().context("short row")?.parse()?;
        }
        ensure!(fields.next().is_none(), "extra fields");
        rows.push(row);
    }
    Ok(rows)
}
struct Scene {
    label: String,
    start: u64,
    end: u64,
}
fn scenes(root: &Path) -> Result<Vec<Scene>> {
    let mut scenes = vec![];
    for line in fs::read_to_string(root.join("scenes.csv"))?.lines().skip(1) {
        let mut parts = line.split(',');
        let label = parts.next().context("missing scene")?.to_string();
        let start = parts.next().context("missing start")?.parse()?;
        let end = parts.next().context("missing end")?.parse()?;
        ensure!(
            parts.next().is_none() && !label.contains(['"', '<']),
            "unexpected scene"
        );
        scenes.push(Scene { label, start, end });
    }
    Ok(scenes)
}
fn totals<const N: usize>(values: &[[u64; N]]) -> [u64; N] {
    std::array::from_fn(|i| values.iter().map(|row| row[i]).sum())
}
fn load<'a>(root: &Path, scenes: &'a [Scene]) -> Result<Vec<Row<'a>>> {
    let base = capture(root, "solo")?;
    let common = targets(root, &base)?;
    let pairs = deadlines::compare(
        &base,
        &capture(root, "geom")?,
        15000,
        false,
        Some(&fs::read_to_string(root.join("host.probe"))?),
    )?;
    let counters = table::<6>(&root.join("compiled.csv"), false)?;
    let sim = table::<3>(&root.join("simulation.csv"), true)?;
    ensure!(
        counters.len() == base.len() && sim.len() == base.len(),
        "invalid probe"
    );
    ensure!(
        sim.iter().enumerate().all(|(i, r)| r[0] == (i + 1) as u64),
        "invalid simulator slices"
    );
    let mut rows = vec![];
    for pair in pairs {
        let frame = pair.after;
        let slice = frame.first - 1..frame.last;
        let scene = scenes
            .iter()
            .find(|s| (s.start..=s.end).contains(&frame.window))
            .context("missing scene")?;
        let [_, before, after] = totals(&sim[slice.clone()]);
        rows.push(Row {
            pair,
            target: common.contains(&frame.index),
            scene: &scene.label,
            probe: pair.profile.context("missing profile")?,
            counters: totals(&counters[slice]),
            simulation: [before, after],
        });
    }
    Ok(rows)
}
fn save(root: &Path, rows: &[Row]) -> Result<()> {
    let header = format!("{HEADER}{PROFILE},persistent,single,scene");
    let mut details = format!("{header},{}\r\n", METRICS.join(","));
    let mut paired = format!("{header}\r\n");
    let mut target = paired.clone();
    for row in rows {
        let line = row.csv();
        paired += &format!("{line}\r\n");
        if row.target {
            target += &format!("{line}\r\n");
        }
        details += &format!(
            "{line},{}\r\n",
            row.counters.map(|n| n.to_string()).join(",")
        );
    }
    fs::write(root.join("paired.csv"), paired)?;
    fs::write(root.join("target.csv"), target)?;
    fs::write(root.join("details.csv"), details)?;
    let data = serde_json::to_string(&rows.iter().map(Row::dashboard).collect::<Vec<_>>())?
        .replace('’', "\\u2019");
    let template = fs::read_to_string(root.join("template.html"))?;
    fs::write(
        root.join("index.html"),
        template.replace("DATA_HERE", &data),
    )?;
    Ok(())
}
pub fn run(root: &Path) -> Result<()> {
    let scenes = scenes(root)?;
    let rows = load(root, &scenes)?;
    save(root, &rows)?;
    stats::groups(root, &rows, scenes.iter().map(|s| s.label.as_str()))?;
    stats::coverage(root, &rows)
}
