use super::{Instruction, COND};
use crate::pages::text::SourceText;
pub(super) fn emit_tail(
    out: &mut String,
    branch: Instruction,
    total: u32,
    guard: &str,
    fast: &str,
) {
    let cost = total + if branch.op < 0x40 { 12 } else { 16 };
    if matches!(branch.op, 0x18 | 0xc3) {
        let target = branch.target().unwrap();
        out.emit_line(format_args!(
            "if {guard}!gb_stop_or_step(ctx) && reserve(ctx,{cost}){{{fast}
                        pc={target};(*ctx).pc=pc;continue;
                        }}else{{"
        ));
        return;
    }
    let cond = COND[usize::from(branch.op >> 3 & 3)];
    let target = branch.target().unwrap();
    let next = branch.next();
    out.emit_line(format_args!(
        "if {guard}!gb_stop_or_step(ctx) && reserve(ctx,{cost}){{{fast}
                    pc=if {cond}{{{target}}}else{{(*ctx).safe_ticks+=4;{next}}};
                    (*ctx).pc=pc;continue;
                    }}else{{"
    ));
}
