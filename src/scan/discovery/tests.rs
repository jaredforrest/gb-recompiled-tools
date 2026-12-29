use super::*;

#[test]
fn explicit_access_excludes_implicit_stack_effects() {
    assert_eq!(access_kind(0xcb, 0x46), "load");
    assert_eq!(access_kind(0xcb, 0x86), "store");
    assert_eq!(access_kind(0xcb, 0x01), "other");
    assert_eq!(access_kind(0x76, 0), "other");
    assert_eq!(access_kind(0xcd, 0), "other");
    assert_eq!(access_kind(0xc9, 0), "other");
    assert_eq!(access_kind(0xc1, 0), "load");
    assert_eq!(access_kind(0xc5, 0), "store");
}

#[test]
fn branch_arms_are_sorted_by_cost_then_physical_address() {
    let mut rom = vec![0; PAGE * 3];
    let mut trace = vec![0; rom.len()];
    // Two instructions in the unobserved fallthrough.
    rom[..2].copy_from_slice(&[0x20, 2]);
    trace[0] = 3;
    trace[4] = 1;
    for bank in 1..=2 {
        let base = bank * PAGE;
        // One instruction at the unobserved absolute target.
        rom[base..base + 3].copy_from_slice(&[0xc2, 5, 0x40]);
        trace[base] = 1;
        trace[base + 3] = 1;
        trace[base + 6] = 3;
    }
    let (arms, busy) = discover(&rom, &trace);
    assert_eq!(arms.len(), 3);
    assert_eq!(arms[0].ops, [PAGE + 5]);
    assert_eq!(arms[1].ops, [2 * PAGE + 5]);
    assert_eq!(arms[2].ops, [2, 3]);
    assert_eq!(&busy[PAGE..PAGE + 7], &[1, 1, 1, 1, 0, 0, 1]);
}

#[test]
fn windows_limit_coverage_even_with_straddling_operands() {
    let mut rom = vec![0; PAGE * 2];
    let mut trace = vec![0; rom.len()];
    rom[PAGE - 1] = 0xc2;
    trace[PAGE - 1] = 3;
    rom[PAGE] = 0x28;
    rom[PAGE + 1] = 0xfd; // relative target in previous window
    trace[PAGE + 2] = 1;
    assert_eq!(missing_successor(&rom, &trace, PAGE), None);
    let (arms, busy) = discover(&rom, &trace);
    assert!(arms.is_empty());
    assert_eq!(busy[PAGE], 0);
}

#[test]
fn stores_and_occupied_operands_end_discovery() {
    let mut rom = vec![0; PAGE * 2];
    let mut trace = vec![0; rom.len()];
    rom[..5].copy_from_slice(&[0x20, 3, 0x00, 0xcb, 0x86]);
    trace[0] = 1;
    trace[5] = 1;
    let (arms, _) = discover(&rom, &trace);
    assert_eq!(arms[0].ops, [2, 3]);
    trace[5] = 0;
    trace[6] = 1;
    assert!(discover(&rom, &trace).0.is_empty());
    trace[4] = 1;
    assert!(discover(&rom, &trace).0.is_empty());
}
