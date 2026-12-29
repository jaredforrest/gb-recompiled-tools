//! Recognizers for complete loop bodies, including exit and back-edge polarity.
pub(super) fn hook(bytes: &[u8], pc: u16) -> Option<String> {
    if let Some(h) = bank_switch(bytes, pc) {
        return Some(h);
    }
    if let [6, 0, 0x21, lo, hi, 9, 0x7e, 0xa7, 0x28, d, ..] = bytes {
        let n = 10 + usize::from(*d);
        if let Some([0x79, 0x0c, 0xfe, end, 0x20, back, ..]) = bytes.get(n..) {
            let table = u16::from_le_bytes([*lo, *hi]);
            if (0xc000..0xe000).contains(&table) && *back as i8 as i32 == -(n as i32 + 6) {
                return Some(format!("empty_entries(ctx,{table},{end});"));
            }
        }
    }
    // A zero first byte skips the payload. Check both absolute jumps,
    // the HRAM alias, and the loop stride before folding empty records.
    if let [0xe0, h, 0x16, page, 0xf0, k, 0x5f, 0x1a, 0xa7, 0xca, l, u, ..] = bytes {
        let tail = u16::from_le_bytes([*l, *u]);
        if h == k && (128..255).contains(h) && (192..224).contains(page) && tail >= pc + 12 {
            if let Some([0xf0, q, 0xc6, step, 0xfe, end, 0xc2, a, b, ..]) =
                bytes.get(usize::from(tail - pc)..)
            {
                if h == q && *step != 0 && u16::from_le_bytes([*a, *b]) == pc {
                    return Some(format!("skip_empty(ctx,{},{page},{step},{end});", h - 128));
                }
            }
        }
    }
    // PUSH BC, repeated copy and advance, stride adjustment, POP BC,
    // DEC C, JR NZ. Require an exact backward edge and the final HL
    // store without post-increment.
    if let [0xc5, tail @ ..] = bytes {
        for width in 1..=38usize {
            let offset = (width - 1) * 3;
            match tail.get(offset..) {
                Some([0x1a, 0x22, 0x13, ..]) => continue,
                Some([0x1a, 0x77, 0x13, 1, lo, hi, 9, 0xc1, 0x0d, 0x20, back, ..])
                    if i32::from(*back as i8) == -(offset as i32 + 12) =>
                {
                    return Some(format!(
                        "bulk_strided(ctx,{width},{});",
                        u16::from_le_bytes([*lo, *hi])
                    ));
                }
                _ => break,
            }
        }
    }
    match bytes {
        [0x22, 0x0d, 0x20, 0xfc, ..] => Some("bulk_fill(ctx);".into()),
        [0x2a, 0xfe, n, 0x20, 0xfb, ..] => Some(format!("bulk_find(ctx,{n});")),
        [0x1a, 0x1b, 0x32, 0x0a, 0x0b, 0x32, 0x1a, 0x1b, 0x32, 0x0a, 0x0b, 0x32, 0xf0, s, 0x3d, 0xe0, t, 0x20, 0xed, ..]
            if s == t && (128..255).contains(s) =>
        {
            Some(format!("global_transfer(ctx,2,{});", s - 128))
        }
        [0xf0, y, 0xc6, dy, 0x86, 0x12, 0x23, 0xf0, x, 0xc6, dx, 0x86, 0x1c, 0x12, 0x1c, 0x0a, 0x03, 0xc5, 0x47, 0xfa, lo, hi, 0xcb, 0x37, 0xe6, 15, 0xfe, special, 0x20, 4, 0x3e, alternate, 0x18, 8, 0xcb, 0x27, 0xcb, 0x27, 0x4f, 0xcb, 0x27, 0x81, 0x80, 0xc1, 0x12, 0x23, 0x1c, 0x7e, 0xcb, 0x4f, 0x28, 3, 0xf0, flags, 0xb6, 0x23, 0x12, 0x1c, 0xcb, 0x47, 0x28, 0xc2, ..]
            if [y, x, flags].into_iter().all(|s| (128..255).contains(s))
                && (0xc0..0xe0).contains(hi) =>
        {
            let selector = u16::from_le_bytes([*lo, *hi]) - 0xc000;
            Some(format!("if records(ctx,[{},{},{}],[{dy},{dx}],{selector},{special},{alternate}){{(*ctx).pc={};return 1;}}",y-128,x-128,flags-128,pc+62))
        }
        [0xd1, 0x73, ..] => rows(bytes, pc),
        _ => None,
    }
}

fn rows(bytes: &[u8], pc: u16) -> Option<String> {
    for copies in [1, 2] {
        let mut body = Vec::new();
        for words in 1..=20 {
            body.push(0xd1);
            for store in [0x73, 0x72] {
                for _ in 0..copies {
                    body.extend([store, 0x2c]);
                }
            }
            let Some(tail) = bytes.strip_prefix(&body[..body.len() - 1]) else {
                break;
            };
            let (adjust, len) = match tail {
                [0x23, 5, 0x20, d, ..] if *d as i8 as i32 == -(body.len() as i32 + 3) => {
                    (0, body.len() + 3)
                }
                [0x3e, k, 0x85, 0x6f, 0x30, 1, 0x24, 5, 0x20, d, ..]
                    if *k != 0 && *d as i8 as i32 == -(body.len() as i32 + 9) =>
                {
                    (*k, body.len() + 9)
                }
                _ => continue,
            };
            return Some(format!(
                "if sys_rows(ctx,{words},{copies},{adjust})!=0{{(*ctx).pc={};return 1;}}",
                usize::from(pc) + len
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn require_complete_loop_and_exact_back_edge() {
        let code = [0xd1, 0x73, 0x2c, 0x72, 0x23, 5, 0x20, 0xf8];
        assert!(hook(&code, 0x4000).unwrap().contains("sys_rows(ctx,1,1,0)"));
        for i in 0..code.len() {
            assert!(hook(&code[..i], 0x4000).is_none());
            let mut changed = code;
            changed[i] ^= 1;
            assert!(hook(&changed, 0x4000).is_none());
        }
    }
    #[test]
    fn empty_record_requires_matching_alias_and_target() {
        let mut code = [
            0xe0, 0x88, 0x16, 0xc0, 0xf0, 0x88, 0x5f, 0x1a, 0xa7, 0xca, 0x0c, 1, 0xf0, 0x88, 0xc6,
            8, 0xfe, 0, 0xc2, 0, 1,
        ];
        assert!(hook(&code, 0x100).is_some());
        for i in [5, 10, 13, 18, 19] {
            code[i] ^= 1;
            assert!(hook(&code, 0x100).is_none());
            code[i] ^= 1;
        }
    }
    #[test]
    fn require_wram_and_forward_skip() {
        let mut loop_body = [
            6, 0, 0x21, 0, 0xc0, 9, 0x7e, 0xa7, 0x28, 0, 0x79, 0x0c, 0xfe, 7, 0x20, 0xf0,
        ];
        assert!(hook(&loop_body, 0).is_some());
        loop_body[4] = 0xff;
        assert!(hook(&loop_body, 0).is_none());
    }
}
// Fixed-window MBC3 calls can reserve one event window for a bank switch
// and both stack accesses. Return paths must read the actual guest stack.
fn bank_switch(bytes: &[u8], pc: u16) -> Option<String> {
    if pc >= 0x4000 {
        return None;
    }
    let a = super::REG[7];
    let b = super::REG[0];
    let bc = super::PAIR[0];
    let hl = super::PAIR[2];
    let (slot, cost, prefix, suffix, push) = match bytes {
        [0xf0, s, 0xf5, 0x3e, n, 0xe0, t, 0xea, _, 0x20..=0x3f, 0xcd, l, h, ..] if s == t => {
            let dst = u16::from_le_bytes([*l, *h]);
            (
                s,
                88,
                format!("{a}={n};"),
                format!("stack_store(ctx,{});(*ctx).pc={dst};", pc + 13),
                true,
            )
        }
        [0xf0, s, 0xf5, 0x78, 0xe0, t, 0xea, _, 0x20..=0x3f, 1, l, h, 0xc5, 0xe9, ..] if s == t => {
            let ret = u16::from_le_bytes([*l, *h]);
            (
                s,
                92,
                format!("{a}={b};"),
                format!("{bc}={ret};stack_store(ctx,{ret});(*ctx).pc={hl};"),
                true,
            )
        }
        [0xf1, 0xe0, s, 0xea, _, 0x20..=0x3f, 0xc9, ..] => (
            s,
            56,
            "(*ctx).af.word=stack_load(ctx)&0xfff0;(*ctx).unpack_flags();".into(),
            "(*ctx).pc=stack_load(ctx);".into(),
            false,
        ),
        [0xc1, 0x78, 0xe0, s, 0xea, _, 0x20..=0x3f, 0xc9, ..] => (
            s,
            60,
            format!("{bc}=stack_load(ctx);{a}={b};"),
            "(*ctx).pc=stack_load(ctx);".into(),
            false,
        ),
        _ => return None,
    };
    if !(128..255).contains(slot) {
        return None;
    }
    let mem = format!("*(*ctx).hram.add({})", slot - 128);
    let (range, save) = if push {
        (
            "0xc004..=0xe000",
            format!("{a}={mem};gb_pack_flags(ctx);stack_store(ctx,(*ctx).af.word);"),
        )
    } else {
        ("0xc000..=0xdffc", String::new())
    };
    Some(format!("if (*ctx).wram_bank==1&&({range}).contains(&(*ctx).sp)&&reserve(ctx,{cost}){{{save}{prefix}{mem}={a};(*ctx).rom_bank_low={a}&127;(*ctx).rom_bank=u16::from((*ctx).rom_bank_low.max(1)&63);{suffix}return 1;}}"))
}

#[cfg(test)]
mod switch_tests {
    use super::*;
    #[test]
    fn guards_mapping_and_hram_aliases() {
        let mut b = [
            0xf0, 0x83, 0xf5, 0x3e, 2, 0xe0, 0x83, 0xea, 0x10, 0x30, 0xcd, 0, 0x42,
        ];
        let h = bank_switch(&b, 100).unwrap();
        assert!(h.contains("reserve(ctx,88)") && h.contains("stack_store(ctx,113)"));
        assert!(bank_switch(&b, 0x4000).is_none());
        for i in [1, 6, 9] {
            let saved = b[i];
            b[i] = 255;
            assert!(bank_switch(&b, 100).is_none());
            b[i] = saved;
        }
    }
}
