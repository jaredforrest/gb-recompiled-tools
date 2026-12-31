use super::{imm, Guard, Lines, Region};
impl Region {
    pub fn assembly(&self) -> String {
        let start = self.entry.pc;
        let name = self.name();
        let l = format!(".L{name}_");
        let mut pro = vec![];
        let mut v = vec![];
        emit!(
            pro,
            ".pushsection .text.{name},\"ax\",@progbits",
            ".align 4",
            ".global {name}",
            ".type {name},@function",
            "{name}:",
            "entry a1,32",
            "l32i a3,a2,12"
        );
        let first = self.blocks[&start].guard.map(Guard::pair);
        if let Some(p) = first {
            let off = 2 * (p - 4);
            emit!(pro, "l16ui a{p},a2,{off}")
        }
        let order: Vec<_> = std::iter::once(start)
            .chain(self.blocks.keys().copied().filter(|&p| p != start))
            .collect();
        for (index, &pc) in order.iter().enumerate() {
            self.emit_block(pc, order.get(index + 1), &l, &mut pro, &mut v);
        }
        for q in self.exits() {
            emit!(v, "{l}x{q}:");
            imm(&mut v, "a12", q);
            emit!(v, "j {l}out")
        }
        emit!(v, "{l}out:", "s16i a12,a2,10", "s32i a3,a2,12");
        save_registers(&mut pro, &mut v, first);
        emit!(pro, "j {l}go");
        emit!(v, "retw", "{l}early:");
        imm(&mut v, "a12", start);
        emit!(
            v,
            "s16i a12,a2,10",
            "retw",
            ".size {name},.-{name}",
            ".popsection"
        );
        pro.extend(v);
        pro.join("\n") + "\n"
    }
    fn emit_block(&self, pc: u16, next: Option<&u16>, l: &str, pro: &mut Lines, v: &mut Lines) {
        let start = self.entry.pc;
        let label = |q| {
            format!(
                "{l}{}{q}",
                if self.blocks.contains_key(&q) {
                    "b"
                } else {
                    "x"
                }
            )
        };
        let b = &self.blocks[&pc];
        let cost = b.cost;
        let fail = format!("{l}x{pc}");
        emit!(v, "{l}b{pc}:", "movi a12,{cost}", "bgeu a12,a3,{fail}");
        if let Some(g) = b.guard {
            g.code(v, &fail)
        }
        if pc == start {
            pro.extend(
                v[1..]
                    .iter()
                    .map(|s| s.replace(&fail, &format!("{l}early"))),
            );
            emit!(v, "{l}go:");
        }
        v.extend_from_slice(&b.code);
        if cost <= 128 {
            emit!(v, "addi a3,a3,-{cost}")
        } else {
            emit!(v, "movi a12,{cost}", "sub a3,a3,a12")
        }
        if let Some(cond) = b.branch {
            let target = label(b.edges[0]);
            emit!(v, "{cond},{target}", "addi a3,a3,4")
        }
        // INVARIANT: lower initializes a successor even for branches. Region copies the final node's edges.
        let fall = b.edges.last().expect("block successor");
        if next != Some(fall) {
            let dest = label(*fall);
            emit!(v, "j {dest}")
        }
    }
}
fn save_registers(pro: &mut Lines, v: &mut Lines, first: Option<u8>) {
    for (p, offset) in (4u8..12).zip([1, 2, 4, 6, 16, 17, 18, 19]) {
        let reg = format!("a{p}");
        if !uses_register(v, &reg) {
            continue;
        }
        let w = if (5..8).contains(&p) { 16 } else { 8 };
        if Some(p) != first {
            emit!(pro, "l{w}ui {reg},a2,{offset}")
        }
        if p == 8 {
            emit!(pro, "addi a8,a8,-1");
            emit!(
                v,
                "movi a12,1",
                "movi a13,0",
                "moveqz a13,a12,a8",
                "s8i a13,a2,16"
            )
        } else {
            emit!(v, "s{w}i {reg},a2,{offset}")
        }
    }
}
fn uses_register(v: &Lines, reg: &str) -> bool {
    v.iter().any(|s| {
        s.split_once(' ')
            .is_some_and(|(_, args)| args.split(',').any(|a| a == reg))
    })
}
