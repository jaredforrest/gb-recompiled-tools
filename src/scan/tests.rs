use super::*;
#[test]
fn require_a_decimal_budget() {
    for bad in ["", "+3", "-1", "3.0", " 0", "18446744073709551616"] {
        assert!(budget(&bad.into()).is_err());
    }
    assert_eq!(budget(&"003".into()).unwrap(), 3);
}

#[test]
fn reject_invalid_input_before_creating_results() {
    let dir = tempfile::tempdir().unwrap();
    let rom = dir.path().join("game.gb");
    let map = dir.path().join("trace");
    let out = dir.path().join("results");
    fs::write(&rom, vec![0; 2 * PAGE]).unwrap();
    for data in [vec![0; PAGE], vec![2; 2 * PAGE], vec![0; 2 * PAGE + 1]] {
        fs::write(&map, data).unwrap();
        assert!(
            run(&[
                rom.clone().into(),
                out.clone().into(),
                map.clone().into(),
                "0".into()
            ])
            .is_err()
        );
        assert!(!out.exists());
    }
}
