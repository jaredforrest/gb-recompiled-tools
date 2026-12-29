use super::*;

#[test]
fn trace_uses_decimal_banks_and_hex_addresses() {
    let size = 11 * PAGE;
    assert_eq!(
        entries("0:ff\n10:40aa\n", size).unwrap(),
        [physical(255), physical(10 * PAGE + 170)]
    );
    for bad in ["ff", "0:4000", "1:8000", "1:fff", "a:4100", "11:4000"] {
        assert!(entries(bad, size).is_err(), "{bad}");
    }
}

#[test]
fn exact_selection_respects_banks_and_limit() {
    let rom = vec![0; 4 * PAGE];
    let mut map = vec![0; rom.len()];
    let indices = [1, PAGE + 1, PAGE * 3 + 1];
    for index in indices {
        map[index] = 1;
    }
    map[1] = 3;
    let sites = |limit| {
        selected(&rom, &map, &[physical(1)], limit)
            .unwrap()
            .into_iter()
            .map(|op| op.site)
            .collect::<Vec<_>>()
    };
    assert_eq!(sites(usize::MAX), indices.map(physical));
    assert_eq!(
        sites(2),
        indices[..2]
            .iter()
            .copied()
            .map(physical)
            .collect::<Vec<_>>()
    );
}

#[test]
fn rejects_invalid_map_and_inconsistent_roots() {
    let rom = vec![0; 2 * PAGE];
    let mut map = vec![0; rom.len()];
    assert!(selected(&rom, &map[..PAGE], &[], 1).is_err());
    assert!(selected(&rom, &map, &[physical(1)], 1).is_err());
    map[1] = 2;
    assert!(selected(&rom, &map, &[], 1).is_err());
}

#[test]
fn exceptional_fetches_stay_in_the_interpreter() {
    let mut rom = vec![0; 2 * PAGE];
    let mut map = vec![0; rom.len()];
    rom[..4].copy_from_slice(&[0x10, 0, 0x76, 0x3c]);
    rom[PAGE - 1] = 0xc3;
    for index in [0, 2, 3, PAGE - 1] {
        map[index] = 1;
    }
    let ops = selected(&rom, &map, &[], usize::MAX).unwrap();
    assert_eq!(ops.len(), 3);
    assert_eq!(emit(ops).1, 1);
}

#[test]
fn never_replace_an_existing_project() {
    let tmp = tempfile::tempdir().unwrap();
    let output = tmp.path().join("project");
    fs::create_dir(&output).unwrap();
    fs::create_dir(tmp.path().join("src")).unwrap();
    fs::write(output.join("Cargo.toml"), "mine").unwrap();
    assert!(project::write(tmp.path(), &output, &[], "").is_err());
    assert_eq!(
        fs::read_to_string(output.join("Cargo.toml")).unwrap(),
        "mine"
    );
    assert!(project::write(tmp.path(), &tmp.path().join("src/child"), &[], "").is_err());
}
