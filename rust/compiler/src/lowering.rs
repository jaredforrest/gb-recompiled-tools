use super::{Instruction, COND, PAIR, REG};
mod transfer;
/// Only register-only operations use the supplied scheduling callback.
/// Bus accesses, control transfers and OAM-sensitive operations retain
/// their exact timing and cannot enter an ordinary register batch.
pub(super) fn lower_with(
    i: Instruction,
    mut step: impl FnMut(String, u8) -> String,
) -> Option<String> {
    // The HALT bug and STOP require the interpreter fetch path.
    if matches!(i.op, 0x76 | 0x10) {
        return None;
    }
    registers(i, &mut step)
        .or_else(|| transfer::memory(i, &mut step))
        .or_else(|| arithmetic(i, &mut step))
        .or_else(|| control(i))
}
fn registers(i: Instruction, step: &mut impl FnMut(String, u8) -> String) -> Option<String> {
    let op = i.op;
    let n = i.value;
    let dst = REG[(op >> 3 & 7) as usize];
    let pair = PAIR[(op >> 4 & 3) as usize];
    let a = REG[7];
    let hl = PAIR[2];
    Some(match op {
        0 => step(String::new(), 4),
        0x07 | 0x0f | 0x17 | 0x1f | 0x27 => {
            let helper = ["rlca", "rrca", "rla", "rra", "daa"][usize::from(op >> 3)];
            step(format!("gb_{helper}(ctx);"), 4)
        }
        0x2f => step(format!("{a}=!{a};(*ctx).f_n=1;(*ctx).f_h=1;"), 4),
        0x3f => step("(*ctx).f_n=0;(*ctx).f_h=0;(*ctx).f_c^=1;".into(), 4),
        0xf9 => step(format!("(*ctx).sp={hl};"), 8),
        0x01 | 0x11 | 0x21 | 0x31 => step(format!("{pair}={n};"), 12),
        0x09 | 0x19 | 0x29 | 0x39 => step(format!("gb_add16(ctx,{pair});"), 8),
        op if op & 0xc7 == 6 && !dst.is_empty() => step(format!("{dst}={n};"), 8),
        op if (op & 0xc6) == 4 && !dst.is_empty() => {
            let f = if op & 1 == 0 { "gb_inc8" } else { "gb_dec8" };
            step(format!("{dst}={f}(ctx,{dst});"), 4)
        }
        0x37 => step("(*ctx).f_n=0;(*ctx).f_h=0;(*ctx).f_c=1;".into(), 4),
        _ => return None,
    })
}
fn arithmetic(i: Instruction, step: &mut impl FnMut(String, u8) -> String) -> Option<String> {
    let op = i.op;
    let n = i.value;
    let next = i.next();
    let src = REG[(op & 7) as usize];
    let hl = PAIR[2];
    let timed = |s: String| format!("{s} (*ctx).pc={next};");
    Some(match op {
        0x80..=0xbf | 0xc6 | 0xce | 0xd6 | 0xde | 0xe6 | 0xee | 0xf6 | 0xfe => {
            let f = ["add", "adc", "sub", "sbc", "and", "xor", "or", "cp"][(op >> 3 & 7) as usize];
            if op >= 0xc0 {
                step(format!("gb_{f}8(ctx,{n});"), 8)
            } else if src.is_empty() {
                timed(format!("gb_{f}8(ctx,gbrt_timed_bus_read8(ctx,{hl},7));"))
            } else {
                step(format!("gb_{f}8(ctx,{src});"), 4)
            }
        }
        0xcb => {
            let r = REG[(n & 7) as usize];
            let bit = (n >> 3) & 7;
            let val = if r.is_empty() { "value" } else { r };
            let body = match n >> 6 {
                0 => {
                    let rot = ["rlc", "rrc", "rl", "rr", "sla", "sra", "swap", "srl"][bit as usize];
                    format!("{val}=gb_{rot}(ctx,{val});")
                }
                1 => format!("gb_bit(ctx,{bit},{val});"),
                2 => format!("{val}&=!(1<<{bit});"),
                _ => format!("{val}|=1<<{bit};"),
            };
            if !r.is_empty() {
                step(body, 8)
            } else if n >> 6 == 1 {
                timed(format!(
                    "gb_bit(ctx,{bit},gbrt_timed_bus_read8(ctx,{hl},11));"
                ))
            } else {
                timed(format!(
                    "let addr={hl};let mut value=gbrt_timed_bus_read8(ctx,addr,11);{body} \
                    gbrt_timed_bus_rmw_write8(ctx,addr,value);"
                ))
            }
        }
        _ => return None,
    })
}
fn control(i: Instruction) -> Option<String> {
    let op = i.op;
    let n = i.value;
    let next = i.next();
    let cond = COND[(op >> 3 & 3) as usize];
    let hl = PAIR[2];
    Some(match op {
        0xe9 => format!("gbrt_timed_jump(ctx,{hl},4);"),
        0xd9 => "gbrt_timed_reti(ctx);".into(),
        0xc4 | 0xcc | 0xd4 | 0xdc => format!(
            "if {cond}{{gbrt_timed_call(ctx,{n},{next});}}else{{gbrt_timed_jump(ctx,{next},12);}}"
        ),
        op if op & 0xc7 == 0xc7 => format!("gbrt_timed_rst(ctx,{},{next});", op & 56),
        0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xc3 | 0xca | 0xd2 | 0xda => {
            let target = i.target()?;
            let t = if op < 0x40 { 12 } else { 16 };
            let jump = format!("gbrt_timed_jump(ctx,{target},{t});");
            if matches!(op, 0x18 | 0xc3) {
                jump
            } else {
                format!(
                    "if {cond}{{{jump}}}else{{gbrt_timed_jump(ctx,{next},{});}}",
                    t - 4
                )
            }
        }
        0xcd => format!("gbrt_timed_call(ctx,{n},{next});"),
        0xc9 => "gbrt_timed_ret(ctx);".into(),
        0xc0 | 0xc8 | 0xd0 | 0xd8 => {
            format!("if {cond}{{gbrt_timed_ret_cc(ctx);}}else{{gbrt_timed_jump(ctx,{next},8);}}")
        }
        _ => return stack(i),
    })
}
fn stack(i: Instruction) -> Option<String> {
    let op = i.op;
    let pair = PAIR[(op >> 4 & 3) as usize];
    let next = i.next();
    let timed = |s: String| format!("{s} (*ctx).pc={next};");
    Some(match op {
        0xe8 => timed(format!("gbrt_timed_add_sp(ctx,{});", next - 1)),
        0xf8 => timed(format!("gbrt_timed_ld_hl_sp_n(ctx,{});", next - 1)),
        0xf5 => timed("gb_pack_flags(ctx);gbrt_timed_push16(ctx,(*ctx).af.word & 0xfff0);".into()),
        0xf1 => timed("(*ctx).af.word=gbrt_timed_pop16(ctx)&0xfff0;(*ctx).unpack_flags();".into()),
        0xc1 | 0xd1 | 0xe1 => timed(format!("{pair}=gbrt_timed_pop16(ctx);")),
        0xc5 | 0xd5 | 0xe5 => timed(format!("gbrt_timed_push16(ctx,{pair});")),
        _ => return None,
    })
}
