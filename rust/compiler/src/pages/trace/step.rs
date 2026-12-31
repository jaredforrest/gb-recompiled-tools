use super::{plain, Graph, Instruction, Path, Site, COND, PAIR, REG};
use crate::text::SourceText;
impl Path {
    pub(super) fn step(
        &mut self,
        i: Instruction,
        site: Site,
        dest: &mut u16,
        stack: &mut Vec<u16>,
        graph: &Graph,
    ) -> Option<(String, u32)> {
        let op = i.op;
        let sp = "(*ctx).sp";
        let push = format!("{sp}.wrapping_sub(0xc002)>8190");
        let pop = format!("{sp}.wrapping_sub(0xc000)>8190");
        let valid = |pc| pc < 0x4000 || (pc < 0x8000 && site.bank != 0);
        let entry = self.entry;
        let resolve = |pc| Site {
            bank: if pc < 0x4000 { 0 } else { entry.bank },
            pc,
        };
        Some(match op {
            0xcd if valid(i.value) && graph.contains_key(&resolve(i.value)) => {
                self.calls += 1;
                self.exit(&push, site, 0);
                stack.push(i.next());
                *dest = i.value;
                (format!("stack_store(ctx,{});", i.next()), 24)
            }
            0xc0 | 0xc8 | 0xd0 | 0xd8 => {
                let cond = COND[usize::from(op >> 3 & 3)];
                let cost = self.cost + 20;
                self.maximum = self.maximum.max(cost);
                self.exit(&format!("({cond}) && {pop}"), site, 0);
                self.body.emit_line(format_args!(
                    "if {cond}{{(*ctx).pc=stack_load(ctx);(*ctx).safe_ticks-={cost};return 1;}}"
                ));
                (String::new(), 8)
            }
            0xc9 if !stack.is_empty() => {
                *dest = stack.pop()?;
                self.exit(&format!("{pop} || trace_top(ctx)!={dest}"), site, 0);
                ("(*ctx).sp+=2;".into(), 16)
            }
            0xc5 | 0xd5 | 0xe5 | 0xf5 | 0xc1 | 0xd1 | 0xe1 | 0xf1 => {
                self.exit(if op & 4 != 0 { &push } else { &pop }, site, 0);
                plain(i)?
            }
            0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xc3 | 0xca | 0xd2 | 0xda => {
                return self.branch(i, dest)
            }
            _ => return self.data(i, site),
        })
    }
    fn data(&mut self, i: Instruction, site: Site) -> Option<(String, u32)> {
        let op = i.op;
        let pair = PAIR[usize::from((op >> 4).min(2))];
        Some(match op {
            3 | 11 | 19 | 27 | 35 | 43 => {
                self.exit(&format!("{pair}>>8==254"), site, 0);
                let f = if op & 8 == 0 { "add" } else { "sub" };
                (format!("{pair}={pair}.wrapping_{f}(1);"), 8)
            }
            2 | 10 | 18 | 26 | 34 | 42 | 50 | 58 | 119 | 70 | 78 | 86 | 94 | 102 | 110 | 126
            | 134 | 142 | 150 | 158 | 166 | 174 | 182 | 190 => self.memory(site, op, pair),
            // A mapper change invalidates the resolved call path.
            0xea if i.value < 0x8000 => return None,
            _ => plain(i)?,
        })
    }
    fn memory(&mut self, site: Site, op: u8, pair: &str) -> (String, u32) {
        let a = REG[7];
        self.indirect += 1;
        let mut code = if matches!(op, 2 | 18 | 34 | 50 | 119) {
            self.exit(&format!("{pair}.wrapping_sub(0xc000)>=8192"), site, 0);
            format!("*(*ctx).wram.add(usize::from({pair}-0xc000))={a};")
        } else {
            self.exit(
                &format!(
                    "{pair}>=32768 && {pair}.wrapping_sub(0xc000)>=8192 && \
                {pair}.wrapping_sub(0xff80)>=127"
                ),
                site,
                0,
            );
            let r = usize::from(op >> 3 & 7);
            if op < 128 {
                let dst = if op < 64 { a } else { REG[r] };
                format!("{dst}=trace_read(ctx,{pair});")
            } else {
                let f = ["add", "adc", "sub", "sbc", "and", "xor", "or", "cp"][r];
                format!("gb_{f}8(ctx,trace_read(ctx,{pair}));")
            }
        };
        if matches!(op, 34 | 42 | 50 | 58) {
            let f = if op < 48 { "add" } else { "sub" };
            code.emit(format_args!("{pair}={pair}.wrapping_{f}(1);"));
        }
        (code, 8)
    }
}
impl Path {
    fn branch(&mut self, i: Instruction, dest: &mut u16) -> Option<(String, u32)> {
        let op = i.op;
        let q = i.target()?;
        if q >= 0x4000 && (q >= 0x8000 || i.site.bank == 0) {
            return None;
        }
        let t = if op < 64 { 12 } else { 16 };
        Some(if matches!(op, 0x18 | 0xc3) {
            *dest = q;
            (String::new(), t)
        } else {
            self.exit(
                COND[usize::from(op >> 3 & 3)],
                Site {
                    pc: q,
                    bank: if q < 0x4000 { 0 } else { self.entry.bank },
                },
                t,
            );
            (String::new(), t - 4)
        })
    }
}
