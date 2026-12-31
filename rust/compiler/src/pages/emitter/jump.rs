use super::{control, emit_run, polls_memory, Emitter, Instruction, Mode, Site, COND};
use crate::text::SourceText;
impl Emitter<'_> {
    pub(super) fn emit_body(
        &self,
        key: u32,
        ops: &[Instruction],
        cold: bool,
        src: &mut String,
        candidate: &mut usize,
    ) {
        let layout = self.layout;
        let Some((&last, prefix)) = ops.split_last() else {
            return;
        };
        if let (0x18 | 0xc3 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xca | 0xd2 | 0xda, Some(target)) =
            (last.op, last.target())
        {
            let conditional = !matches!(last.op, 0x18 | 0xc3);
            let fuse = self.fuse_tail(last, conditional);
            emit_run(candidate, prefix, src, layout, fuse.then_some(last));
            let t = if last.op < 0x40 { 12 } else { 16 };
            if conditional {
                src.emit(format_args!("if {}{{", COND[usize::from(last.op >> 3 & 3)]))
            }
            self.jump(key, last, target, t, src);
            if conditional {
                src.emit_line(format_args!(
                    "}}jump(ctx,{0},{1});if gb_stop_or_step(ctx){{return 1;}}pc={0};\
                    hit=1;continue;",
                    last.next(),
                    t - 4
                ))
            }
        } else if cold && last.op == 0xc9 {
            // Cold blocks contain one instruction. Share the runtime's
            // checked stack path instead of expanding it at every RET.
            src.push_str("gbrt_timed_ret(ctx);");
        } else {
            emit_run(candidate, ops, src, layout, None);
        }
    }
    fn fuse_tail(&self, last: Instruction, conditional: bool) -> bool {
        let threshold = if self.expanded() && !conditional {
            100
        } else {
            1000
        };
        self.mode == Mode::Resident
            && (conditional || (cfg!(feature = "direct-tail") && self.profiled()))
            && self
                .weights
                .and_then(|w| w.get(&last.site))
                .copied()
                .unwrap_or(0)
                >= threshold
            && !polls_memory(self.rom, last)
    }
    fn jump(&self, key: u32, last: Instruction, target: u16, t: u8, src: &mut String) {
        let poll = if polls_memory(self.rom, last) {
            "try_fixed_point(ctx);"
        } else {
            ""
        };
        let Self { layout, mode, .. } = *self;
        if mode == Mode::Link {
            src.emit_line(format_args!(
                "jump(ctx,{target},{t});if gb_stop_or_step(ctx){{return 1;}}{poll}"
            ));
            let linked = layout.and_then(|plan| plan.tail(last.site, target, key));
            if let Some((callee, bank)) = linked {
                // Link one edge per outer entry. No stack growth on
                // cycles between owners. Failed guards resume dispatch.
                let guard = if bank == 0 {
                    String::new()
                } else {
                    format!("&& ((*ctx).rom_bank_low&127).max(1)&63=={bank}")
                };
                src.emit_line(format_args!(
                    "if !NESTED && (*ctx).safe_ticks!=0 && (*ctx).ime_pending==0 && \
                    (*ctx).halt_bug==0 && (*ctx).dma.active==0 && (*ctx).dma.pending==0 \
                    {guard}{{NESTED=true;{callee}(ctx);NESTED=false;}}return 1;"
                ));
            } else {
                src.emit_line(format_args!("pc={target};hit=1;continue;"));
            }
        } else {
            src.emit_line(format_args!(
                "jump(ctx,{target},{t});if gb_stop_or_step(ctx){{return 1;}}{poll}\
                pc={target};hit=1;continue;"
            ));
        }
    }
    pub(super) fn continuation(&self, last: Instruction, src: &mut String) -> bool {
        if matches!(last.op, 0xc4 | 0xcc | 0xd4 | 0xdc) {
            if last.value == last.next() {
                src.push_str("return 1;}\n");
                return true;
            }
            let next = last.next();
            src.emit_line(format_args!(
                "if (*ctx).pc=={next} {{pc={next};hit=1;continue;}}"
            ));
        }
        if matches!(last.op, 0xcd | 0xc4 | 0xcc | 0xd4 | 0xdc)
            && (last.value < 0x4000 || (last.site.pc >= 0x4000 && last.value < 0x8000))
        {
            self.call(last, src);
        } else if matches!(
            last.op,
            0xcd | 0xc4 | 0xcc | 0xd4 | 0xdc | 0xc9 | 0xd9 | 0xe9
        ) || last.op & 0xc7 == 0xc7
        {
            src.push_str("return 1;");
        }
        if !control(last)
            || matches!(
                last.op,
                0xc4 | 0xcc | 0xd4 | 0xdc | 0xc0 | 0xc8 | 0xd0 | 0xd8 | 0xcd
            )
        {
            src.emit_line(format_args!("pc={};hit=1;continue;", last.next()));
        }
        src.push_str("}\n");
        false
    }
    fn call(&self, last: Instruction, src: &mut String) {
        let Self {
            mode,
            layout,
            ref compiled,
            ref aliases,
            ..
        } = *self;
        let bank = if last.value < 0x4000 {
            0
        } else {
            last.site.bank
        };
        let site = Site {
            pc: last.value,
            bank,
        };
        let id = layout.map_or_else(
            || site.key() >> 9,
            |l| l.owners.get(&site).map_or(u32::MAX, |x| x.key()),
        );
        let id = *aliases.get(&id).unwrap_or(&id);
        if compiled.contains(&id) {
            let guard = if last.value >= 0x4000 {
                format!("&& ((*ctx).rom_bank_low&127).max(1)&63=={bank}")
            } else {
                String::new()
            };
            let back = if last.site.pc >= 0x4000 {
                format!("|| ((*ctx).rom_bank_low&127).max(1)&63!={}", last.site.bank)
            } else {
                String::new()
            };
            let callee = self.name(id);
            if mode == Mode::Resident {
                src.emit_line(format_args!(
                    "if !cold_nested(ctx,{callee},{bank},{},{}){{return;}}",
                    last.site.bank,
                    last.next()
                ));
            } else if layout.is_some() {
                let pending = if mode == Mode::Leaf {
                    "(*ctx).ime_pending==0 && "
                } else {
                    ""
                };
                src.emit_line(format_args!("if !NESTED && {pending}(*ctx).safe_ticks!=0 \
                    {guard}{{NESTED=true;{callee}(ctx);NESTED=false;if \
                    (*ctx).pc!={}||(*ctx).safe_ticks==0||gb_stop_or_step(ctx)||(*ctx).halted!=0 \
                    {back}{{return;}}}}else{{return;}}",last.next()));
            } else {
                src.emit_line(format_args!("if depth>0 && (*ctx).safe_ticks!=0 {guard}{{{callee}(ctx,{},\
                    depth-1); if \
                    (*ctx).pc!={}||(*ctx).safe_ticks==0||gb_stop_or_step(ctx)||(*ctx).halted!=0 \
                    {back}{{return 1;}}}}else{{return 1;}}",last.value,last.next()));
            }
        } else {
            src.push_str("return 1;");
        }
    }
}
