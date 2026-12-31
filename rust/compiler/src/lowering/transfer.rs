use super::{Instruction, PAIR, REG};
pub(super) fn memory(
    i: Instruction,
    step: &mut impl FnMut(String, u8) -> String,
) -> Option<String> {
    let op = i.op;
    let n = i.value;
    let next = i.next();
    let src = REG[(op & 7) as usize];
    let dst = REG[(op >> 3 & 7) as usize];
    let pair = PAIR[(op >> 4 & 3) as usize];
    let a = REG[7];
    let hl = PAIR[2];
    let timed = |s: String| format!("{s} (*ctx).pc={next};");
    let read = |dst: &str, addr: &str, ticks: u8| {
        timed(format!(
            "{dst}=gbrt_timed_bus_read8(ctx,{addr},{});",
            ticks - 1
        ))
    };
    let write = |addr: &str, value: &str, ticks: u8| {
        timed(format!(
            "gbrt_timed_bus_write8(ctx,{addr},{value},{});",
            ticks - 1
        ))
    };
    Some(match op {
        0x0b | 0x1b | 0x2b | 0x3b => timed(format!("gbrt_timed_dec16(ctx,&raw mut {pair});")),
        0x34 | 0x35 => {
            let helper = if op == 0x34 { "inc8" } else { "dec8" };
            timed(format!(
                "let addr={hl};let old=gbrt_timed_bus_read8(ctx,addr,7);let value=gb_{helper}(ctx,\
                old);gbrt_timed_bus_rmw_write8(ctx,addr,value);"
            ))
        }
        0xe2 => write(&format!("0xff00|u16::from({})", REG[1]), a, 8),
        0xf2 => read(a, &format!("0xff00|u16::from({})", REG[1]), 8),
        0x40..=0x7f if src.is_empty() => read(dst, hl, 8),
        0x40..=0x7f if dst.is_empty() => write(hl, src, 8),
        0x40..=0x7f => step(format!("{dst}={src};"), 4),
        0x03 | 0x13 | 0x23 | 0x33 => timed(format!("gbrt_timed_inc16(ctx,&raw mut {pair});")),
        0x36 => write(hl, &n.to_string(), 12),
        0x22 | 0x32 | 0x2a | 0x3a => {
            let delta = if op & 16 == 0 { 1 } else { -1 };
            timed(if op & 8 == 0 {
                format!("gbrt_timed_hl_write_auto(ctx,{a},{delta});")
            } else {
                format!("{a}=gbrt_timed_hl_read_auto(ctx,{delta});")
            })
        }
        _ => return indirect(i, read, write),
    })
}
fn indirect(
    i: Instruction,
    read: impl Fn(&str, &str, u8) -> String,
    write: impl Fn(&str, &str, u8) -> String,
) -> Option<String> {
    let op = i.op;
    let n = i.value;
    let pair = PAIR[(op >> 4 & 3) as usize];
    let a = REG[7];
    Some(match op {
        0x02 | 0x0a | 0x12 | 0x1a | 0xea | 0xfa | 0xe0 | 0xf0 => {
            let (addr, t) = match op {
                0xea | 0xfa => (n.to_string(), 16),
                0xe0 | 0xf0 => ((0xff00 + n).to_string(), 12),
                _ => (pair.to_string(), 8),
            };
            if matches!(op, 0x02 | 0x12 | 0xea | 0xe0) {
                write(&addr, a, t)
            } else {
                read(a, &addr, t)
            }
        }
        _ => return None,
    })
}
