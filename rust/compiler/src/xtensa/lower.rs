use super::{alu, cb, get, imm, put, Guard, Instruction, Node};
mod ram;
pub(super) fn lower(i: Instruction) -> Option<Node> {
    branch(i)
        .or_else(|| registers(i))
        .or_else(|| ram::indirect(i))
        .or_else(|| direct(i))
        .or_else(|| arithmetic(i))
}
fn branch(i: Instruction) -> Option<Node> {
    let o = i.op;
    let r = o >> 3 & 7;
    let mut edges = vec![i.next()];
    let mut branch = None;
    let ticks = match o {
        0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xc3 | 0xca | 0xd2 | 0xda => {
            edges[0] = i.target()?;
            if !matches!(o, 0x18 | 0xc3) {
                branch = Some(["bnez a8", "beqz a8", "beqz a11", "bnez a11"][usize::from(r & 3)]);
                edges.push(i.next());
            }
            if o < 64 {
                12
            } else {
                16
            }
        }
        _ => return None,
    };
    Some(Node {
        ticks,
        guard: None,
        code: vec![],
        branch,
        edges,
    })
}
fn registers(i: Instruction) -> Option<Node> {
    let o = i.op;
    let n = i.value;
    let s = o & 7;
    let r = o >> 3 & 7;
    let p = 5 + (o >> 4).min(2);
    let mut v = vec![];
    let mut guard = None;
    let ticks = match o {
        64..=127 if r != 6 && s != 6 => {
            let x = get(&mut v, s);
            put(&mut v, r, x);
            4
        }
        1 | 17 | 33 => {
            imm(&mut v, &format!("a{p}"), n);
            12
        }
        0..=63 if s == 6 && r != 6 => {
            imm(&mut v, "a12", n);
            put(&mut v, r, "a12");
            8
        }
        3 | 11 | 19 | 27 | 35 | 43 => {
            guard = Some(Guard::Oam(p));
            let by = if o & 8 == 0 { 1 } else { -1 };
            emit!(v, "addi a{p},a{p},{by}", "extui a{p},a{p},0,16");
            8
        }
        9 | 25 | 41 => {
            emit!(
                v,
                "xor a10,a7,a{p}",
                "add a7,a7,a{p}",
                "xor a10,a10,a7",
                "extui a10,a10,12,1",
                "extui a11,a7,16,1",
                "extui a7,a7,0,16",
                "movi a9,0"
            );
            8
        }
        _ => return inc_dec(i),
    };
    Some(Node {
        ticks,
        guard,
        code: v,
        branch: None,
        edges: vec![i.next()],
    })
}
fn direct(i: Instruction) -> Option<Node> {
    let o = i.op;
    let n = i.value;
    let mut v = vec![];
    let ticks = match o {
        224 | 240 if (128..255).contains(&n) => {
            let off = n - 128;
            let op = if o == 240 { "l8ui" } else { "s8i" };
            emit!(v, "l32i a12,a2,792", "{op} a4,a12,{off}");
            12
        }
        234 | 250 if (0xc000..0xe000).contains(&n) => {
            let page = (n - 0xc000) & 0xff00;
            let off = n & 255;
            let op = if o == 250 { "l8ui" } else { "s8i" };
            emit!(v, "l32i a12,a2,780");
            if page != 0 {
                emit!(v, "addmi a12,a12,{page}")
            }
            emit!(v, "{op} a4,a12,{off}");
            16
        }
        _ => return None,
    };
    Some(Node {
        ticks,
        guard: None,
        code: v,
        branch: None,
        edges: vec![i.next()],
    })
}
fn arithmetic(i: Instruction) -> Option<Node> {
    let o = i.op;
    let n = i.value;
    let s = o & 7;
    let r = o >> 3 & 7;
    let mut v = vec![];
    let ticks = match o {
        128..=191 if s != 6 => {
            let x = get(&mut v, s);
            alu(&mut v, r, x);
            4
        }
        192..=255 if s == 6 => {
            imm(&mut v, "a12", n);
            alu(&mut v, r, "a12");
            8
        }
        203 if n & 7 != 6 => {
            cb(&mut v, n as u8);
            8
        }
        _ => return None,
    };
    Some(Node {
        ticks,
        guard: None,
        code: v,
        branch: None,
        edges: vec![i.next()],
    })
}
fn inc_dec(i: Instruction) -> Option<Node> {
    let o = i.op;
    let s = o & 7;
    let r = o >> 3 & 7;
    let mut v = vec![];
    let ticks = match o {
        0..=63 if (s == 4 || s == 5) && r != 6 => {
            let x = get(&mut v, r);
            let sub = s - 4;
            let by = if sub == 1 { -1 } else { 1 };
            emit!(
                v,
                "addi a13,{x},{by}",
                "xor a10,a13,{x}",
                "extui a10,a10,4,1",
                "movi a9,{sub}",
                "extui a8,a13,0,8"
            );
            put(&mut v, r, "a8");
            4
        }
        _ => return None,
    };
    Some(Node {
        ticks,
        guard: None,
        code: v,
        branch: None,
        edges: vec![i.next()],
    })
}
