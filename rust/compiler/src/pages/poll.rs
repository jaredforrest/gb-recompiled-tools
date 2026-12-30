// Recognize a fixed WRAM poll only when the complete backward branch matches.
pub(super) fn hook(bytes: &[u8], pc: u16) -> String {
    let [0x21, lo, hi, 0xaf, 0xb6, 0x23, 0xb6, 0x23, 0x23, 0xb6, tail @ ..] = bytes else {
        return String::new();
    };
    let and = match tail {
        [0x20, 0xf4, ..] => false,
        [0xa7, 0x20, 0xf3, ..] => true,
        _ => return String::new(),
    };
    let end = pc + 12 + u16::from(and);
    let addr = u16::from_le_bytes([*lo, *hi]);
    if !(0xc000..=0xdffc).contains(&addr) {
        return String::new();
    }
    format!(
        "if poll_bytes(ctx,{},{and}){{(*ctx).pc={end};pc={end};hit=1;continue;}}",
        addr - 0xc000
    )
}
