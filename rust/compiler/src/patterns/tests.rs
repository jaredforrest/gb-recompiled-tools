use super::*;
#[test]
fn require_complete_loop_and_exact_back_edge() {
    let code = [0xd1, 0x73, 0x2c, 0x72, 0x23, 5, 0x20, 0xf8];
    assert!(hook(&code, 0x4000).unwrap().contains("sys_rows(ctx,1,1,0)"));
    for i in 0..code.len() {
        assert!(hook(&code[..i], 0x4000).is_none());
        let mut changed = code;
        changed[i] ^= 1;
        assert!(hook(&changed, 0x4000).is_none());
    }
}
#[test]
fn empty_record_requires_matching_alias_and_target() {
    let mut code = [
        0xe0, 0x88, 0x16, 0xc0, 0xf0, 0x88, 0x5f, 0x1a, 0xa7, 0xca, 0x0c, 1, 0xf0, 0x88, 0xc6, 8,
        0xfe, 0, 0xc2, 0, 1,
    ];
    assert!(hook(&code, 0x100).is_some());
    for i in [5, 10, 13, 18, 19] {
        code[i] ^= 1;
        assert!(hook(&code, 0x100).is_none());
        code[i] ^= 1;
    }
}
#[test]
fn require_wram_and_forward_skip() {
    let mut loop_body = [
        6, 0, 0x21, 0, 0xc0, 9, 0x7e, 0xa7, 0x28, 0, 0x79, 0x0c, 0xfe, 7, 0x20, 0xf0,
    ];
    assert!(hook(&loop_body, 0).is_some());
    loop_body[4] = 0xff;
    assert!(hook(&loop_body, 0).is_none());
}
#[test]
fn guards_mapping_and_hram_aliases() {
    let mut b = [
        0xf0, 0x83, 0xf5, 0x3e, 2, 0xe0, 0x83, 0xea, 0x10, 0x30, 0xcd, 0, 0x42,
    ];
    let h = bank_switch(&b, 100).unwrap();
    assert!(h.contains("reserve(ctx,88)") && h.contains("stack_store(ctx,113)"));
    assert!(bank_switch(&b, 0x4000).is_none());
    for i in [1, 6, 9] {
        let saved = b[i];
        b[i] = 255;
        assert!(bank_switch(&b, 100).is_none());
        b[i] = saved;
    }
}
