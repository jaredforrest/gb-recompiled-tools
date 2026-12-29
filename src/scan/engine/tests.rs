use super::{PAGE, Rom, analyze};

fn image(mbc: u8, size: u8) -> Vec<u8> {
    let mut data = vec![0xff; 2 * PAGE];
    data[0x147] = mbc;
    data[0x148] = size;
    data
}

#[test]
fn bank_numbers_follow_controller_wiring() {
    let data = image(1, 5);
    let rom = Rom::new(&data);
    let mut map = rom.seed(None).mapper;
    assert_eq!(map.bank(&rom, PAGE), None);
    map.write(&rom, 0x2000, Some(0));
    map.write(&rom, 0x4000, Some(1));
    assert_eq!(map.bank(&rom, PAGE), Some(33));
    assert_eq!(map.bank(&rom, 0), Some(0));
    map.write(&rom, 0x6000, Some(1));
    assert_eq!(map.bank(&rom, 0), Some(32));

    let data = image(0x19, 8);
    let rom = Rom::new(&data);
    let mut map = rom.seed(Some(1)).mapper;
    map.write(&rom, 0x2000, Some(0xff));
    map.write(&rom, 0x3000, Some(1));
    assert_eq!(map.bank(&rom, PAGE), Some(511));
    map.write(&rom, 0x3000, None);
    assert_eq!(map.bank(&rom, PAGE), None);
}

#[test]
fn unknown_rom_size_keeps_mbc1_home_window() {
    let data = image(1, 255);
    let rom = Rom::new(&data);
    let map = rom.seed(Some(1)).mapper;
    assert_eq!(map.bank(&rom, 0x150), Some(0));
    assert_eq!(map.bank(&rom, PAGE), None);
}

#[test]
fn joined_inputs_revisit_indirect_jump_without_duplicate_sites() {
    let mut data = image(1, 0);
    // JP HL first sees 4000, then a second incoming edge with HL=400A.
    let code = [0x21, 0, 0x40, 0x28, 3, 0x21, 10, 0x40, 0xe9];
    data[0x100..0x100 + code.len()].copy_from_slice(&code);
    data[PAGE] = 0xc9;
    let result = analyze(&data, false);
    assert_eq!(
        &result.sites[5..],
        &[(0, 256), (0, 259), (0, 264), (0, 261), (1, 0x4000)]
    );
    assert_eq!(
        result.diagnostics,
        [
            "1,16384,uncertain_entry_point,inferred",
            "0,264,unresolved_indirect_jump,unresolved",
        ]
    );
}

#[test]
fn restart_table_entries_are_data_and_infer_code_targets() {
    let mut data = image(0, 0);
    data[0x28..0x2b].copy_from_slice(&[0x87, 0xe1, 0xe9]);
    data[0x100..0x105].copy_from_slice(&[0xef, 0x80, 0, 0, 0]);
    data[0x80] = 0xc9;
    let result = analyze(&data, false);
    assert!(result.sites.contains(&(0, 0x80)));
    assert!(!result.sites.contains(&(0, 0x101)));
    assert_eq!(
        result.diagnostics,
        [
            "0,128,uncertain_entry_point,inferred",
            "0,42,unresolved_indirect_jump,unresolved",
        ]
    );
}

#[test]
fn invalid_opcodes_stop_and_static_pointer_seeds_precede_reset() {
    let mut data = image(0, 0);
    data[0x150..0x152].copy_from_slice(&[0x80, 0x01]);
    data[0x180] = 0xc9;
    data[0x100] = 0xd3;
    let result = analyze(&data, false);
    assert_eq!(result.sites[0], (0, 0x180));
    assert!(!result.sites.contains(&(0, 0x100)));
    assert_eq!(
        result.diagnostics,
        ["0,256,undefined_instruction,unresolved"]
    );
}

#[test]
fn cartridge_write_routes_jump_to_the_selected_bank() {
    let mut data = image(0x10, 1);
    data.resize(4 * PAGE, 0xff);
    // LD A,3 / LD (2000),A / JP 4000
    data[0x100..0x108].copy_from_slice(&[0x3e, 3, 0xea, 0, 0x20, 0xc3, 0, 0x40]);
    data[3 * PAGE] = 0xc9;
    let result = analyze(&data, false);
    assert_eq!(result.sites.last(), Some(&(3, 0x4000)));
    assert_eq!(
        result.diagnostics,
        ["3,16384,uncertain_entry_point,inferred"]
    );
}
