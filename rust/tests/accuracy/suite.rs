//! Run public cartridges independently and fail on DMG regressions.
mod cases;
use std::{
    env, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

fn group(path: &Path, moon: &Path) -> &'static str {
    if !path.starts_with(moon) {
        return "blargg";
    }
    let stem = path.file_stem().unwrap().to_string_lossy();
    if ["-S", "-sgb", "-sgb2", "-mgb", "-dmg0"]
        .iter()
        .any(|suffix| stem.ends_with(suffix))
    {
        "other-model"
    } else {
        "dmg"
    }
}
fn status(runner: &Path, path: &Path) -> io::Result<String> {
    let out = cases::command(runner, 30).arg(path).output()?;
    if cases::timed_out(out.status.code()) {
        return Ok("TIMEOUT host".into());
    }
    if !out.status.success() {
        return Ok(format!(
            "ERROR {} {:?}",
            out.status,
            cases::tail(&out.stderr, 100)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .find(|s| s.contains(" pc="))
        .unwrap_or("ERROR no status")
        .into())
}
fn accepted(model: &str, result: &str) -> bool {
    result.starts_with("PASS ") || (model == "other-model" && result.starts_with("FAIL "))
}
fn main() -> io::Result<ExitCode> {
    let args = env::args_os()
        .skip(1)
        .map(|arg| PathBuf::from(arg).canonicalize())
        .collect::<io::Result<Vec<_>>>()?;
    let [runner, blargg, moon] = args.as_slice() else {
        panic!("usage: suite RUNNER BLARGG MOONEYE")
    };
    let mut tests = cases::collect(blargg, &["cpu_instrs"], 12)?;
    tests.push(blargg.join("instr_timing/instr_timing.gb"));
    tests.extend(cases::collect(moon, &["build/acceptance"], 75)?);
    let mut failed = false;
    cases::run(
        &tests,
        |path| status(runner, path),
        |path, outcome| {
            let model = group(path, moon);
            let result = outcome?;
            println!(
                "{model} {} {result}",
                path.file_name().unwrap().to_string_lossy()
            );
            failed |= !accepted(model, &result);
            Ok(())
        },
    )?;
    Ok(ExitCode::from(u8::from(failed)))
}

#[test]
fn diagnostic_scope() {
    let moon = Path::new("moon");
    assert_eq!(group(Path::new("moon/case-S.gb"), moon), "other-model");
    assert_eq!(group(Path::new("moon/case-dmgABCmgb.gb"), moon), "dmg");
    assert_eq!(group(Path::new("other/case-S.gb"), moon), "blargg");
    assert!(accepted("other-model", "FAIL pc=0"));
    assert!(!accepted("dmg", "FAIL pc=0"));
    assert!(!accepted("other-model", "TIMEOUT host"));
    assert!(!accepted("other-model", "ERROR no status"));
}
