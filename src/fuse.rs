use super::*;
use crate::lower::Step;
use std::io::Write;
#[derive(clap::Args)]
pub struct Options {
    root: PathBuf,
    #[arg(long)]
    counts: Option<PathBuf>,
    #[arg(long)]
    report: Option<PathBuf>,
    #[arg(long)]
    test_header: Option<PathBuf>,
    #[arg(long, conflicts_with = "limit")]
    all: bool,
    #[arg(long, default_value_t = 64, allow_negative_numbers = true)]
    limit: i64,
    #[arg(long,conflicts_with_all=["profile_eligible","report","counts","test_header"])]
    profile: bool,
    #[arg(long,conflicts_with_all=["report","counts","test_header"])]
    profile_eligible: bool,
}
type Sources = Vec<(PathBuf, String)>;
struct Group {
    score: u64,
    file: usize,
    chain: Vec<Step>,
}
fn rank(data: &Sources, hits: &[u32]) -> Vec<Group> {
    let mut groups = vec![];
    let mut offset = 0;
    for (file, (_, s)) in data.iter().enumerate() {
        for chain in lower::runs(s) {
            let score = u64::from(hits[offset + chain[0].index]) * (chain.len() - 1) as u64;
            if score > 0 {
                groups.push(Group { score, file, chain });
            }
        }
        offset += sites().find_iter(s).count();
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.score));
    groups
}
fn report(path: &Path, data: &Sources, groups: &[Group], selected: usize) -> Result<()> {
    let mut out = fs::File::create(path)?;
    write!(
        out,
        "rank,file,bank_pc,exit_pc,length,cycles,weight,selected\r\n"
    )?;
    for (i, g) in groups.iter().enumerate() {
        let mut name = data[g.file]
            .0
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        if name.contains([',', '"', '\r', '\n']) {
            name = format!("\"{}\"", name.replace('"', "\"\""))
        }
        let chain = &g.chain;
        let cost = chain.iter().map(|s| s.ticks).sum::<u32>();
        write!(
            out,
            "{},{name},{},{},{},{cost},{},{}\r\n",
            i + 1,
            chain[0].entry,
            chain.last().unwrap().exit,
            chain.len(),
            g.score,
            u8::from(i < selected)
        )?;
    }
    Ok(())
}
fn test_header(path: &Path, selected: &[Group], header: &str) -> Result<()> {
    let mut out = fs::File::create(path)?;
    writeln!(
        out,
        r#"#ifdef GBTOOLS_RUST_HARNESS
#include "cart_internal.h"
typedef struct {{ unsigned bank, start, length; int (*execute)(GBContext *); }} Group;
#endif
{header}"#
    )?;
    let mut rows = vec![];
    for (i, g) in selected.iter().enumerate() {
        let first = &g.chain[0].entry;
        let (bank, pc) = first.rsplit_once(':').unwrap_or(("0", first));
        let label = &g.chain.last().unwrap().label;
        let block = emit::block(&g.chain, None).replace(&format!("goto {label};"), "return 1;");
        writeln!(
            out,
            "static int group{i}(GBContext *ctx) {{ {block} return 0; }}"
        )?;
        rows.push(format!(
            "{{{},0x{pc},{},group{i}}}",
            hex(bank)?,
            g.chain.len()
        ));
    }
    writeln!(
        out,
        "#ifndef GBTOOLS_RUST_HARNESS\nstatic\n#endif\nconst Group groups[] = {{ {} }};",
        rows.join(",\n")
    )?;
    Ok(())
}
fn fuse(options: &Options, data: &mut Sources, count: usize) -> Result<()> {
    let hits = if let Some(path) = &options.counts {
        let bytes = fs::read(path)?;
        ensure!(bytes.len() == 4 * count, "wrong profile length");
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect()
    } else {
        vec![1; count]
    };
    let choices = rank(data, &hits);
    let n = if options.all {
        choices.len()
    } else {
        choices.len().min(options.limit.max(0) as usize)
    };
    let selected = &choices[..n];
    let helpers = emit::header(&options.root)?;
    if let Some(p) = &options.report {
        report(p, data, &choices, n)?;
    }
    if let Some(p) = &options.test_header {
        test_header(p, selected, &helpers)?;
    }
    let mut edits = vec![Vec::new(); data.len()];
    for group in selected {
        edits[group.file].push((group.chain[0].pos, emit::block(&group.chain, None)));
    }
    for ((_, s), mut changes) in data.iter_mut().zip(edits) {
        if changes.is_empty() {
            continue;
        }
        changes.sort_unstable_by_key(|item| std::cmp::Reverse(item.0));
        for (pos, block) in changes {
            s.insert_str(pos, &block);
        }
        *s = s.replacen(INCLUDE, &format!("{INCLUDE}\n{helpers}"), 1);
    }
    let instructions = selected.iter().map(|g| g.chain.len()).sum::<usize>();
    println!(
        "candidates {} groups {n} instructions {instructions}",
        choices.len()
    );
    Ok(())
}
pub fn run(options: Options) -> Result<()> {
    let mut data = vec![];
    let mut count = 0;
    for path in files(&options.root, "cart_funcs_")? {
        let src = fs::read_to_string(&path)?;
        ensure!(
            !src.contains("gb_fuse_"),
            "expected fresh cart_funcs sources"
        );
        count += sites().find_iter(&src).count();
        data.push((path, src));
    }
    ensure!(!data.is_empty(), "expected fresh cart_funcs sources");
    if options.profile || options.profile_eligible {
        let helpers = options
            .profile_eligible
            .then(|| emit::header(&options.root))
            .transpose()?;
        emit::instrument(&mut data, count, helpers.as_deref());
    } else {
        fuse(&options, &mut data, count)?;
    }
    for (path, s) in data {
        fs::write(path, s)?;
    }
    Ok(())
}
