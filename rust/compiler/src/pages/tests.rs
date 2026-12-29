use super::*;
#[test]
fn boundary_requires_positive_equal_counts() {
    let a = Site { pc: 511, bank: 0 };
    let b = Site { pc: 512, bank: 0 };
    assert!(keep_boundary(a, b, None));
    for (left, right, keep) in [(1, 1, false), (0, 0, true), (2, 1, true), (1, 2, true)] {
        let w = BTreeMap::from([(a, left), (b, right)]);
        assert_eq!(keep_boundary(a, b, Some(&w)), keep);
    }
}

#[test]
fn weight_then_physical_address() {
    let rom = vec![0; 49152];
    let a = select(&rom, "2 02:4000\n2 01:4000\n1 00:0100", 1).unwrap();
    let b = select(&rom, "1 00:0100\n2 01:4000\n2 02:4000", 1).unwrap();
    assert_eq!(
        a.keys().next(),
        Some(&Site {
            bank: 1,
            pc: 0x4000
        })
    );
    assert_eq!(generate(&rom, &a), generate(&rom, &b));
    assert!(select(&rom, "bogus", 1).is_err());
    assert!(select(&rom, "1 01:4000\n2 01:4000", 1).is_err());
    assert!(select(&rom, "1 03:4000", 1).is_err());
    assert!(select(&rom, "1 01:8000", 1).is_err());
    assert!(select(&rom, "2 01:4000", 0).is_err());
}
#[test]
fn reject_impossible_trials_and_low_yield_paths() {
    assert!(Policy::measured("1 0 2 40").is_err());
    assert!(Policy::measured("1 2 2").is_err());
    let Policy::Measured(set) =
        Policy::measured("1 0 0 0\n2 1000 1000 79999\n3 1000 1000 80000\n4 1500 999 200000")
            .unwrap()
    else {
        unreachable!()
    };
    assert_eq!(set, BTreeSet::from([3]));
}
