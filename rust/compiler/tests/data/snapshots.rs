
// The harness runs in its private fixture directory, with no external ROM.
pub unsafe fn check_snapshots() {
    let c = gb_context_create(cartridge::cart_default_config());
    assert!(!c.is_null());
    let rom = [0u8; 32768];
    assert!(gb_context_load_rom(c, rom.as_ptr(), rom.len()));
    gb_context_reset(c, true);
    let bin = c"snapshot.bin".as_ptr();
    let json = c"snapshot.json".as_ptr();
    (*c).pc = 0x1234;
    (*c).bc.word = 0x6448;
    *(*c).hram.add(5) = 0x8d;
    *(*c).wram.add(7) = 0x3a;
    assert!(gb_context_save_state_file(c, bin));
    assert!(gb_context_write_state_json(c, json));
    let before = std::fs::read_to_string("snapshot.json").unwrap();
    assert!(before.contains("\"pc\": 4660"));
    let mut file = std::fs::read("snapshot.bin").unwrap();
    assert_eq!(&file[..4], b"GBSV");

    (*c).pc = 0x42;
    (*c).bc.word = 1;
    *(*c).hram.add(5) = 0;
    *(*c).wram.add(7) = 0;
    assert!(gb_context_load_state_file(c, bin));
    assert_eq!(((*c).pc, (*c).bc.word), (0x1234, 0x6448));
    assert_eq!((*(*c).hram.add(5), *(*c).wram.add(7)), (0x8d, 0x3a));
    assert!(gb_context_write_state_json(c, json));
    assert_eq!(std::fs::read_to_string("snapshot.json").unwrap(), before);

    for size in [3, file.len() - 1] {
        std::fs::write("snapshot.bin", &file[..size]).unwrap();
        assert!(!gb_context_load_state_file(c, bin));
    }
    file[0] ^= 0xff;
    std::fs::write("snapshot.bin", file).unwrap();
    assert!(!gb_context_load_state_file(c, bin));
    gb_context_destroy(c);
}
