use super::*;

fn inspect(mode: &str, text: &str, expected: &[&str], verdict: &mut Verdict) {
    let mut found = vec![];
    for line in text.lines() {
        let Some((name, _)) = line.split_once(' ') else {
            continue;
        };
        if !expected.contains(&name) {
            continue;
        }
        println!("{mode} {line}");
        found.push(name);
        let mut count = 0;
        for value in line.split("different=").skip(1) {
            let digits = value.split(|c: char| !c.is_ascii_digit()).next().unwrap();
            if let Ok(n) = digits.parse::<u64>() {
                count += 1;
                verdict.failed |= n != 0;
            } else {
                verdict.errors = true;
            }
        }
        verdict.errors |= count != if name == "PPU" { 2 } else { 1 };
    }
    if found != expected {
        println!("{mode} missing or unexpected summaries {found:?}");
        verdict.errors = true;
    }
}
pub fn check(build: &Path, out: &Path, verdict: &mut Verdict) -> io::Result<()> {
    let mut probes: Vec<(&str, &[&str])> = vec![
        ("reads", &["READ"; 16]),
        ("irq", &["IRQ"]),
        ("timer", &["TIMER"]),
        ("dma", &["DMA"]),
        ("bus", &["BUS"; 2]),
        ("apu", &["WAVE", "APU", "APU", "APU", "APU"]),
    ];
    for mode in [
        "ppu",
        "control",
        "aligned",
        "aligned-control",
        "guest",
        "guest-control",
    ] {
        probes.push((mode, &["BGP", "SCX", "PPU"]));
    }
    for (mode, expected) in probes {
        let path = out.join(format!("{mode}.log"));
        let log = fs::File::create(&path)?;
        let status = cases::command(&build.join("hardware"), 30)
            .arg(mode)
            .stdout(log.try_clone()?)
            .stderr(log)
            .status();
        if !status.is_ok_and(|s| s.success()) {
            println!("{mode} ERROR");
            verdict.errors = true;
        }
        inspect(mode, &fs::read_to_string(path)?, expected, verdict);
    }
    Ok(())
}
#[test]
fn strict_results() {
    for (text, code) in [
        ("PPU LY_different=0 STAT_different=0", 0),
        ("PPU LY_different=0 STAT_different=1", 1),
        ("PPU LY_different=0", 2),
        ("", 2),
        ("PPU LY_different=1 STAT_different=bad", 2),
    ] {
        let mut verdict = Verdict::default();
        inspect("ppu", text, &["PPU"], &mut verdict);
        assert_eq!(verdict.code(), code);
    }
    let mut verdict = Verdict::default();
    verdict.record("NO_RESULT");
    verdict.record("PASS");
    assert_eq!(verdict.code(), 1);
    verdict.record("ERROR");
    assert_eq!(verdict.code(), 2);
}
