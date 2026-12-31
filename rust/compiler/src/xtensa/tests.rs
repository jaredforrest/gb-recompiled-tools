use super::*;
#[test]
fn deterministic_loop_and_protected_boundary() {
    let mut rom = vec![0x76; 16384];
    rom[..8].copy_from_slice(&[0x1a, 0x13, 0x22, 0x0b, 0x78, 0xb1, 0x20, 0xf8]);
    let entry = Site { pc: 0, bank: 0 };
    let discover = |protect| Region::discover(&rom, entry, |_| true, |p| p == protect);
    assert!(discover(2).is_none());
    let r = discover(8).unwrap();
    assert_eq!(r.exits(), BTreeSet::from([0, 1, 2, 3, 8]));
    let asm = r.assembly();
    assert!(asm.contains("bnez a8") && asm.contains("retw") && !asm.contains("l32r"));
    assert_eq!(asm, discover(8).unwrap().assembly());
}
#[test]
fn reject_io_and_unbounded_access() {
    for bytes in [[0xf0, 0x44], [0xe0, 0xff], [0xcb, 0x06], [0x76, 0]] {
        assert!(lower(Site { bank: 0, pc: 0 }.decode(&bytes).unwrap()).is_none());
    }
}
#[test]
fn indirect_wram_blocks_are_guarded() {
    for op in [0x34, 0x35, 0x36, 0x46, 0x66, 0x6e, 0x70, 0x75, 0x86, 0xbe] {
        let node = lower(Site { bank: 0, pc: 0 }.decode(&[op, 0x5a]).unwrap()).unwrap();
        assert!(matches!(node.guard, Some(Guard::Ram(7))));
        assert_eq!(node.ticks, if op < 0x40 { 12 } else { 8 });
    }
}
#[test]
fn dead_values_and_live_stores() {
    let mut lines = ["movi a12,9", "movi a12,4", "s8i a12,a2,1", "movi a13,0"]
        .map(String::from)
        .to_vec();
    region::eliminate(&mut lines);
    assert_eq!(lines, ["movi a12,4", "s8i a12,a2,1"]);
}

#[test]
fn straight_path_requires_opt_in_and_stops_before_io() {
    let rom = [0x78, 0xb1, 0x47, 0x78, 0x4f, 0xe0, 0x40];
    let entry = Site { pc: 0, bank: 0 };
    assert!(Region::discover(&rom, entry, |_| true, |_| false).is_none());
    let path = Region::discover_path(&rom, entry, |_| true, |_| false, false).unwrap();
    assert_eq!(path.exits(), BTreeSet::from([0, 5]));
    assert!(Region::discover_path(&rom, entry, |_| true, |pc| pc == 4, false).is_none());
}
