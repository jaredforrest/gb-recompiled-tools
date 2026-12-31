use super::{alu, get, imm, put, Guard, Instruction, Node};
pub(super) fn indirect(i: Instruction) -> Option<Node> {
    let o = i.op;
    let p = 5 + (o >> 4).min(2);
    let mut v = vec![];
    let ticks = match o {
        2 | 10 | 18 | 26 | 34 | 42 | 50 | 58 | 119 | 126 => {
            let op = if matches!(o, 10 | 26 | 42 | 58 | 126) {
                "l8ui"
            } else {
                "s8i"
            };
            emit!(
                v,
                "l32i a13,a2,780",
                "extui a12,a{p},0,13",
                "add a12,a12,a13",
                "{op} a4,a12,0"
            );
            if matches!(o, 34 | 42 | 50 | 58) {
                let by = if o < 48 { 1 } else { -1 };
                emit!(v, "addi a7,a7,{by}")
            }
            8
        }
        _ => return read(i).or_else(|| write(i)).or_else(|| modify(i)),
    };
    Some(Node {
        ticks,
        guard: Some(Guard::Ram(p)),
        code: v,
        branch: None,
        edges: vec![i.next()],
    })
} // All indirect accesses are block heads. Reject anything outside
  // the linear 8 KiB WRAM window before touching memory or flags.
fn read(i: Instruction) -> Option<Node> {
    let o = i.op;
    let r = o >> 3 & 7;
    let mut v = vec![];
    let ticks = match o {
        0x46 | 0x4e | 0x56 | 0x5e | 0x66 | 0x6e | 0x86 | 0x8e | 0x96 | 0x9e | 0xa6 | 0xae
        | 0xb6 | 0xbe => {
            emit!(
                v,
                "l32i a13,a2,780",
                "extui a12,a7,0,13",
                "add a12,a12,a13",
                "l8ui a12,a12,0"
            );
            if o < 0x80 {
                put(&mut v, r, "a12");
            } else {
                alu(&mut v, r, "a12");
            }
            8
        }
        _ => return None,
    };
    Some(Node {
        ticks,
        guard: Some(Guard::Ram(7)),
        code: v,
        branch: None,
        edges: vec![i.next()],
    })
}
fn write(i: Instruction) -> Option<Node> {
    let o = i.op;
    let n = i.value;
    let s = o & 7;
    let mut v = vec![];
    let ticks = match o {
        0x70..=0x75 | 0x36 => {
            if o == 0x36 {
                imm(&mut v, "a12", n);
            } else {
                get(&mut v, s);
            }
            emit!(
                v,
                "l32i a13,a2,780",
                "extui a14,a7,0,13",
                "add a14,a14,a13",
                "s8i a12,a14,0"
            );
            if o == 0x36 {
                12
            } else {
                8
            }
        }
        _ => return None,
    };
    Some(Node {
        ticks,
        guard: Some(Guard::Ram(7)),
        code: v,
        branch: None,
        edges: vec![i.next()],
    })
}
fn modify(i: Instruction) -> Option<Node> {
    let o = i.op;
    let mut v = vec![];
    let ticks = match o {
        0x34 | 0x35 => {
            let sub = o & 1;
            let by = if sub == 1 { -1 } else { 1 };
            emit!(
                v,
                "l32i a13,a2,780",
                "extui a14,a7,0,13",
                "add a14,a14,a13",
                "l8ui a12,a14,0",
                "addi a13,a12,{by}",
                "xor a10,a13,a12",
                "extui a10,a10,4,1",
                "movi a9,{sub}",
                "extui a8,a13,0,8",
                "s8i a8,a14,0"
            );
            12
        }
        _ => return None,
    };
    Some(Node {
        ticks,
        guard: Some(Guard::Ram(7)),
        code: v,
        branch: None,
        edges: vec![i.next()],
    })
}
