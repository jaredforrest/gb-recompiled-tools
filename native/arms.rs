use super::{Pair, Random};
struct Arm {
    bank: u16,
    source: u16,
    first: u16,
    join: u16,
    length: u16,
}

#[derive(Clone, Copy)]
pub(super) struct TrialMode {
    pub(super) branches: bool,
    pub(super) trace: bool,
}

unsafe fn trial(pair: &Pair, arm: &Arm, rng: &mut Random, mode: TrialMode) -> u64 {
    let TrialMode { branches, trace } = mode;
    pair.prepare(arm.bank, if branches { arm.source } else { arm.first }, rng);
    if branches {
        pair.step(trace);
        // The already observed successor need not be the arm's rejoin.
        // Both machines must agree on that successor, then this trial ends.
        if (*pair.compiled).pc != arm.first {
            return 1;
        }
    }
    for _ in 0..arm.length {
        pair.step(trace);
    }
    assert_eq!((*pair.compiled).pc, arm.join);
    u64::from(arm.length) + u64::from(branches)
}

pub(super) unsafe fn run(pair: &Pair, mode: TrialMode, fixture: bool, rows: &[[u16; 6]]) {
    let mut rng = Random(187);
    let mut steps = 0;
    let mut count = 0u64;
    for &[bank, source, first, join, length, selected] in rows {
        if selected == 0 {
            continue;
        }
        assert!((1..=8).contains(&length) && first < join && join < 0x8000);
        let arm = Arm {
            bank,
            source,
            first,
            join,
            length,
        };
        count += 1;
        for _ in 0..1024 {
            steps += trial(pair, &arm, &mut rng, mode);
        }
    }
    assert!(count > 0, "no selected arms");
    if fixture {
        assert_eq!(count, 16);
        assert_eq!(steps, if mode.branches { 24547 } else { 16384 });
    }
    println!(
        "{count} arms, {} trials, {steps} steps passed",
        count * 1024
    );
}
