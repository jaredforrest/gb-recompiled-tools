use gb_static::pages::discover::discover;
#[test]
fn bounded_branch_and_symbol_order() {
    let mut rom = vec![0xc9; 32768];
    rom[0x100..0x105].copy_from_slice(&[0x20, 2, 0x00, 0xc9, 0xc9]);
    rom[0x3fff] = 0;
    let a = discover(&rom, "01:4000 label\n00:0100 start\n00:0103 next\n00:3fff").unwrap();
    assert_eq!(
        a,
        discover(&rom, "00:3fff\n00:0103\n00:100\n01:4000\n01:4000 ; alias").unwrap()
    );
    assert_eq!(
        a,
        "fn 00:0100 0100 0102 0104\nfn 00:0103 0103\nfn 00:3fff 3fff\nfn 01:4000 4000\n"
    );
    rom[0x100] = 0xc9;
    assert_eq!(discover(&rom, "00:100").unwrap(), "fn 00:0100 0100\n");
}
#[test]
fn invalid_inputs() {
    let rom = vec![0xc9; 32768];
    for s in [
        "",
        "00:4000",
        "01:100",
        "02:4000",
        "fn 00:0100 0100",
        "00:100\n00:ff80 hram_dma",
    ] {
        assert!(discover(&rom, s).is_err(), "{s}");
    }
}

#[test]
fn sampled_indirect_targets_never_cross_banks() {
    use gb_static::pages::discover::trained;
    let mut rom = vec![0xc9; 3 * 16384];
    rom[0x100] = 0xe9;
    let syms = "00:0100\n01:4100";
    let counts = "1 00:0123\n3 02:4100\n2 01:4000";
    assert_eq!(
        trained(&rom, syms, Some(counts)).unwrap(),
        "fn 00:0100 0100 0123\nfn 01:4100 4000 4100\nfn 02:4100 4100\n"
    );
    assert!(trained(&rom, syms, Some("1 02:4100\n2 02:4100")).is_err());
}

#[test]
fn dma_requires_one_exact_source() {
    let mut rom = vec![0xc9; 32768];
    let stub = [0x3e, 0xc0, 0xe0, 0x46, 0x3e, 0x28, 0x3d, 0x20, 0xfd, 0xc9];
    let syms = "00:0100\n00:ff80 hram_dma";
    rom[500..510].copy_from_slice(&stub);
    assert_eq!(
        discover(&rom, syms).unwrap(),
        "fn 00:0100 0100\ndma ff80 500\n"
    );
    rom[600..610].copy_from_slice(&stub);
    assert!(discover(&rom, syms).is_err());
}
