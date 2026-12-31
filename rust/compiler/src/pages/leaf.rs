//! Lower a register ALU operation followed by RET. The windowed ABI
//! keeps ctx in a2 across callx8. a8/a9 are short-lived temporaries and
//! a10/a11 overlap the callee's incoming a2/a3. Never cross a pending EI.
use super::Instruction;
use crate::pages::text::SourceText;

pub(super) fn emit(ops: &[Instruction], name: &str, asm: &mut String) -> bool {
    let [i, ret] = ops else { return false };
    if ret.op != 0xc9 || ret.site.pc != i.next() || !(0x80..=0xbf).contains(&i.op) || i.op & 7 == 6
    {
        return false;
    }
    let byte = [3, 2, 5, 4, 7, 6, 0, 1][(i.op & 7) as usize];
    let op = ["add", "adc", "sub", "sbc", "and", "xor", "or", "cp"][(i.op >> 3 & 7) as usize];
    let pc = ret.site.pc;
    let l = format!(".L{name}");
    asm.emit_line(format_args!(
        r#".pushsection .text.{name},"ax",@progbits
.align 4
.literal_position
.literal {l}_pc,{pc}
.literal {l}_alu,gb_{op}8
.literal {l}_tick,gb_tick
.literal {l}_ret,gbrt_timed_ret
.global {name}
.type {name},@function
{name}:
.begin no-transform
entry a1,32
l16ui a8,a2,10
l32r a9,{l}_pc
beq a8,a9,{l}_return
l8ui a11,a2,{byte}
l32r a8,{l}_alu
mov.n a10,a2
callx8 a8
l32r a8,{l}_pc
s16i a8,a2,10
l32i.n a8,a2,12
bgeui a8,5,{l}_fast
movi.n a11,4
l32r a8,{l}_tick
mov.n a10,a2
callx8 a8
l16ui a8,a2,24
_beqz a8,{l}_return
{l}_stop:
retw.n
{l}_fast:
addi a8,a8,-4
s32i.n a8,a2,12
l16ui a8,a2,24
bnez a8,{l}_stop
{l}_return:
l32r a8,{l}_ret
mov.n a10,a2
callx8 a8
retw.n
.end no-transform
.size {name},.-{name}
.popsection"#
    ));
    true
}
