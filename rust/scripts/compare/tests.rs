use super::*;
#[test]
fn literals_and_registers() {
    let mut a = Stats::default();
    let mut b = Stats::default();
    a.record(0, "l32r a8, 4000 <pool> (5000 <helper>)");
    b.record(0, "l32r a8, 4100 <pool> (6000 <helper>)");
    let x = [0x81, 2, 3, 4];
    let y = [0x81, 5, 6, 4];
    assert!(literal_only(&x, &y, &a, &b));
    assert!(!literal_only(&x, &[0x91, 5, 6, 4], &a, &b));
    assert!(!literal_only(&x, &[0x81, 5, 6, 7], &a, &b));
    b.record(0, "l32r a8, 4100 <pool> (6000 <other>)");
    assert!(!literal_only(&x, &y, &a, &b));
    let mut c = Stats::default();
    c.record(0, "l32r a9, 4100 <pool> (6000 <helper>)");
    assert_eq!(divergence(&a, &c), "register,0,0,l32r,l32r");
    c.record(3, "s32i.n a10, a1, 12");
    assert_eq!((c.stack, c.regs), (1, 0x602));
}
#[test]
fn control_edges_are_relative() {
    let mut a = Stats::default();
    let mut b = Stats::default();
    a.at(0x42000000, 4, "bnez a8, 42000010 <leaf+0x10>");
    b.at(0x42000100, 4, "bnez a8, 42000110 <leaf+0x10>");
    assert_eq!(a.flow, b.flow);
    a.at(0x42000000, 7, "j 42000010");
    b.at(0x42000100, 7, "j 42000112");
    assert_ne!(a.flow, b.flow);
    a.record(15, "l32r a8, 4000 <pool> (5000 <gb_tick>)");
    assert_ne!(a.runtime_refs(), b.runtime_refs());
}
fn image(addr: usize, code: &[u8]) -> Image {
    BTreeMap::from([(
        "body_0001".into(),
        Function {
            addr,
            code: code.to_vec(),
        },
    )])
}
#[test]
fn check_lengths_locations_and_names() {
    let a = image(8, &[1, 2]);
    assert!(compare(&a, &a, Vec::new()).unwrap());
    for (b, status) in [
        (image(9, &[1, 2]), "moved"),
        (image(8, &[1, 3]), "changed"),
        (image(8, &[1]), "changed"),
        (Image::new(), "missing"),
    ] {
        let mut csv = Vec::new();
        assert!(!compare(&a, &b, &mut csv).unwrap());
        assert!(String::from_utf8(csv)
            .unwrap()
            .ends_with(&format!(",{status}\n")));
    }
    assert!(!compare(&Image::new(), &a, Vec::new()).unwrap());
}
