// Compare the actual linked instructions, including relocated operands.
// A body byte match alone does not establish the values of out-of-line literals.
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fs,
    process::{Command, ExitCode},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
#[derive(Default)]
struct Function {
    addr: usize,
    code: Vec<u8>,
}
type Image = BTreeMap<String, Function>;
fn tool(tool: &str, args: &[&str]) -> Result<String> {
    let prefix = env::var("CROSS_COMPILE").unwrap_or("xtensa-esp32s3-elf-".into());
    let out = Command::new(format!("{prefix}{tool}"))
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    Ok(String::from_utf8(out.stdout)?)
}
#[path = "compare/stats.rs"]
mod stats;
#[cfg(test)]
use stats::Stats;
use stats::{divergence, literal_only, stats};
#[path = "compare/elf.rs"]
mod elf;
use elf::load;
#[cfg(test)]
#[path = "compare/tests.rs"]
mod tests;
fn compare(a: &Image, b: &Image, mut out: impl std::io::Write) -> Result<bool> {
    writeln!(out,"symbol,reference_address,candidate_address,reference_bytes,candidate_bytes,first_difference,status")?;
    let mut equal = true;
    for prefix in ["body_", "native_"] {
        equal &= compare_prefix(prefix, a, b, &mut out)?;
    }
    Ok(equal)
}
fn compare_prefix(
    prefix: &str,
    a: &Image,
    b: &Image,
    out: &mut impl std::io::Write,
) -> Result<bool> {
    let mut total = 0;
    let mut same = 0;
    let mut located = 0;
    let mut sizes = [0usize; 2];
    for name in a
        .keys()
        .chain(b.keys())
        .filter(|s| s.starts_with(prefix))
        .collect::<BTreeSet<_>>()
    {
        total += 1;
        let empty = Function::default();
        let x = a.get(name).unwrap_or(&empty);
        let y = b.get(name).unwrap_or(&empty);
        let (m, n) = (x.code.len(), y.code.len());
        sizes[0] += m;
        sizes[1] += n;
        let first = x
            .code
            .iter()
            .zip(&y.code)
            .position(|(x, y)| x != y)
            .or_else(|| (m != n).then_some(m.min(n)));
        let status = match (m, n, first) {
            (0, _, _) => "extra",
            (_, 0, _) => "missing",
            (_, _, Some(_)) => "changed",
            _ if x.addr == y.addr => "exact",
            _ => "moved",
        };
        same += usize::from(matches!(status, "exact" | "moved"));
        located += usize::from(status == "exact");
        writeln!(
            out,
            "{name},{:08x},{:08x},{m},{n},{},{status}",
            x.addr,
            y.addr,
            first.map_or(String::new(), |v| v.to_string())
        )?;
    }
    eprintln!(
        "{prefix} {same}/{total} identical bytes, {located} at identical addresses, {} -> {} bytes",
        sizes[0], sizes[1]
    );
    Ok(located == total)
}
fn lowering(left: &str, right: &str) -> Result<bool> {
    let a = load(left)?;
    let b = load(right)?;
    let sa = stats(left, &a)?;
    let sb = stats(right, &b)?;
    println!(
        "symbol,ref_insns,ref_calls,ref_stack_words,ref_l32r,ref_frame_bytes,\
        new_insns,new_calls,new_stack_words,new_l32r,new_frame_bytes,\
        ref_reg_mask,new_reg_mask,first_shape_change,ref_offset,new_offset,\
        ref_op,new_op,ref_branches,new_branches,same_flow,same_runtime_literals,body"
    );
    for (name, x) in &a {
        let Some(y) = b.get(name) else { continue };
        let u = sa.get(&x.addr).ok_or("missing reference disassembly")?;
        let v = sb.get(&y.addr).ok_or("missing candidate disassembly")?;
        let status = if x.code == y.code {
            "same_bytes"
        } else if literal_only(&x.code, &y.code, u, v) {
            "literal_displacement"
        } else {
            "different"
        };
        println!(
            "{name},{},{},{:04x},{:04x},{},{},{},{},{},{status}",
            u.csv(),
            v.csv(),
            u.regs,
            v.regs,
            divergence(u, v),
            u.flow.len(),
            v.flow.len(),
            u.flow == v.flow,
            u.runtime_refs() == v.runtime_refs()
        );
    }
    Ok(true)
}

fn run() -> Result<bool> {
    let args: Vec<_> = env::args().skip(1).collect();
    if let [a, b, flag] = args.as_slice() {
        if flag == "--lowering" {
            return lowering(a, b);
        }
    }
    let [a, b] = args.as_slice() else {
        return Err("usage: compare-functions reference.elf candidate.elf".into());
    };
    compare(&load(a)?, &load(b)?, std::io::stdout().lock())
}
fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
