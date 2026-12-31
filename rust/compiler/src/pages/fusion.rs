use super::{Instruction, PAIR, REG};
// A dynamic address is guarded at run entry, before any register writes.
// Only the first operation can use this guard. Later indirect operations
// must start a fresh run because the pointer may have changed.
pub(super) fn memory_prefix(i: Instruction) -> Option<(String, String, u32)> {
    let op = i.op;

    let pair = match op {
        0x02 | 0x0a => PAIR[0],
        0x12 | 0x1a => PAIR[1],
        _ => PAIR[2],
    };
    let body = access(i)?;
    let update = match op {
        0x22 | 0x2a => format!("{pair}+=1;"),
        0x32 | 0x3a => format!("{pair}-=1;"),
        _ => String::new(),
    };
    Some((
        format!("{pair}.wrapping_sub(0xc000)<8192 && "),
        format!("let cell=(*ctx).wram.add(usize::from({pair}-0xc000));{body}{update}"),
        if matches!(op, 0x34..=0x36) { 12 } else { 8 },
    ))
}
fn access(i: Instruction) -> Option<String> {
    let op = i.op;
    let a = REG[7];
    let r = usize::from(op >> 3 & 7);
    let body = match op {
        0x02 | 0x12 | 0x22 | 0x32 => format!("*cell={a};"),
        0x0a | 0x1a | 0x2a | 0x3a => format!("{a}=*cell;"),
        0x46 | 0x4e | 0x56 | 0x5e | 0x66 | 0x6e | 0x7e => format!("{}=*cell;", REG[r]),
        0x70..=0x75 | 0x77 => format!("*cell={};", REG[usize::from(op & 7)]),
        0x36 => format!("*cell={};", i.value),
        0x34 => "*cell=gb_inc8(ctx,*cell);".into(),
        0x35 => "*cell=gb_dec8(ctx,*cell);".into(),
        0x80..=0xbf if op & 7 == 6 => {
            let name = ["add", "adc", "sub", "sbc", "and", "xor", "or", "cp"][r];
            format!("gb_{name}8(ctx,*cell);")
        }
        _ => return None,
    };
    Some(body)
}
