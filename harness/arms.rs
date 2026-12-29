use super::{Random, Result, ffi::*, machine::Machine};
use std::{
    env,
    fs::File,
    io::{BufRead, BufReader},
};

struct Arm {
    bank: u8,
    start: u16,
    join: u16,
    count: u32,
}
fn parse(line: &str, branches: bool) -> Result<Option<Arm>> {
    let mut columns = line.split(',');
    let mut next = || {
        columns
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or("invalid arm row")
    };
    let [bank, source, first, join, count, selected] =
        [next()?, next()?, next()?, next()?, next()?, next()?];
    if selected == 0 {
        return Ok(None);
    }
    if bank > 255 || !(1..=8).contains(&count) || first >= join || join >= 0x8000 {
        return Err("invalid selected arm".into());
    }
    let start = u16::try_from(if branches { source } else { first }).map_err(|e| e.to_string())?;
    Ok(Some(Arm {
        bank: bank as u8,
        start,
        join: join as u16,
        count: count + u32::from(branches),
    }))
}
fn trial(arm: &Arm, rng: &mut Random, a: &mut Machine, b: &mut Machine) -> Result<u64> {
    let acc = rng.sample() as u8;
    let pairs = [rng.sample(), rng.sample(), 0xc000 + (rng.sample() & 8191)];
    let flags = (rng.sample() & 0xf0) as u8;
    for machine in [&mut *a, &mut *b] {
        machine.prepare(arm.bank, arm.start, acc, pairs, flags);
        machine.sp = 0xdff0;
    }
    for steps in 0..arm.count {
        if a.pc == arm.join {
            return Ok(steps.into());
        }
        let before = a.total_interpreter_cycles;
        let ticks = a.step(GBExecutionMode_GB_EXECUTION_GENERATED);
        if ticks == 0 || ticks != b.step(GBExecutionMode_GB_EXECUTION_INTERPRETER) {
            return Err("step timing mismatch".into());
        }
        if a.used_dispatch_fallback != 0 || before != a.total_interpreter_cycles {
            return Err("unexpected fallback".into());
        }
        a.compare(b)?;
    }
    if a.pc != arm.join {
        return Err("missed join".into());
    }
    Ok(arm.count.into())
}
pub fn run() -> std::result::Result<(), (u8, String)> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let branches = args.len() == 2 && args[1] == "branches";
    if args.len() != 1 && !branches {
        return Err((2, "expected arms.csv [branches]".into()));
    }
    let mut lines = BufReader::new(File::open(&args[0]).map_err(|e| (2, e.to_string()))?).lines();
    lines
        .next()
        .ok_or((2, "missing header".into()))?
        .map_err(|e| (2, e.to_string()))?;
    let mut a = Machine::create().map_err(|e| (2, e))?;
    let mut b = Machine::create().map_err(|e| (2, e))?;
    let mut rng = Random(187);
    let (mut arms, mut steps) = (0u64, 0u64);
    for line in lines {
        let line = line.map_err(|e| (2, e.to_string()))?;
        let Some(arm) = parse(&line, branches).map_err(|e| (2, e))? else {
            continue;
        };
        arms += 1;
        for i in 0..1024 {
            steps += trial(&arm, &mut rng, &mut a, &mut b)
                .map_err(|e| (1, format!("trial {i} PC {:04x}: {e}", arm.start)))?;
        }
    }
    if arms == 0 {
        return Err((2, "no selected arms".into()));
    }
    println!("{arms} arms, {} trials, {steps} steps passed", arms * 1024);
    Ok(())
}
