use super::{lower_with, profile_lower, Instruction, Mode, COND, PAIR, REG};
use crate::text::SourceText;
fn writes(i: Instruction) -> bool {
    matches!(i.op,0x02|0x12|0x22|0x32|0x34..=0x36|0x70..=0x77|0xc5|0xd5|0xe5|0xf5|0xe2|0xe0|0xea)
        || (i.op == 0xcb && i.value & 7 == 6 && i.value >> 6 != 1)
}
pub(super) fn plain(i: Instruction) -> Option<(String, u32)> {
    let n = i.value;
    let a = REG[7];
    // The fixed window stays mapped across this MBC3 bank write.
    if i.op == 0xea && i.site.pc < 0x4000 && (0x2000..0x4000).contains(&n) {
        return Some((
            format!(
                "(*ctx).rom_bank_low={a}&127;\
            (*ctx).rom_bank=u16::from((*ctx).rom_bank_low.max(1)&63);"
            ),
            16,
        ));
    }
    if matches!(i.op, 0xf0 | 0xe0 | 0xfa | 0xea) {
        let addr = if matches!(i.op, 0xe0 | 0xf0) {
            0xff00 + n
        } else {
            n
        };
        let ticks = if matches!(i.op, 0xe0 | 0xf0) { 12 } else { 16 };
        let location = match addr {
            0xff80..=0xfffe => format!("*(*ctx).hram.add({})", addr - 0xff80),
            0xc000..=0xdfff => format!("*(*ctx).wram.add({})", addr - 0xc000),
            _ => return None,
        };
        let access = if matches!(i.op, 0xf0 | 0xfa) {
            format!("{a}={location};")
        } else {
            format!("{location}={a};")
        };
        return Some((access, ticks));
    }
    if matches!(i.op, 0xf1 | 0xf5) {
        return Some(if i.op == 0xf5 {
            (
                "gb_pack_flags(ctx);stack_store(ctx,(*ctx).af.word);".to_string(),
                16,
            )
        } else {
            ("let v=stack_load(ctx);(*ctx).af.word=v&0xfff0;(*ctx).f_z=(v>>7) as u8&1;(*ctx).f_n=(v>>6) as \
                u8&1;(*ctx).f_h=(v>>5) as u8&1;(*ctx).f_c=(v>>4) as u8&1;".into(),12)
        });
    }
    if matches!(i.op, 0xc5 | 0xd5 | 0xe5) {
        let pair = PAIR[usize::from(i.op >> 4 & 3)];
        return Some((format!("stack_store(ctx,{pair});"), 16));
    }
    if matches!(i.op, 0xc1 | 0xd1 | 0xe1) {
        let pair = PAIR[usize::from(i.op >> 4 & 3)];
        return Some((format!("{pair}=stack_load(ctx);"), 12));
    }
    let mut plain = None;
    lower_with(i, |code, ticks| {
        plain = Some((code, u32::from(ticks)));
        String::new()
    })?;
    plain
}
fn end_check(i: Instruction) -> String {
    let mut guard = String::from("if gb_stop_or_step(ctx){return 1;}");
    if writes(i) {
        guard.push_str("if (*ctx).dma.active!=0||(*ctx).dma.pending!=0{return 1;}");
        if i.site.pc >= 0x4000
            && !matches!(i.op, 0xe0 | 0xe2)
            && !(i.op == 0xea && i.value >= 0x8000)
        {
            guard.emit(format_args!(
                "if ((*ctx).rom_bank_low&127).max(1)&63!={}{{return 1;}}",
                i.site.bank
            ));
        }
    }
    guard
}
pub(super) fn scalar(i: Instruction, mode: Mode) -> String {
    let op = i.op;
    if op == 0x76 {
        // INVARIANT: profile_lower handles 0x76 directly before delegating to lower.
        return profile_lower(i).expect("HALT lowering");
    }
    let raw = raw(i, mode);
    format!("{{{raw}{}}}", end_check(i))
}
fn raw(i: Instruction, mode: Mode) -> String {
    let compact = matches!(mode, Mode::Compact | Mode::Resident);
    let op = i.op;
    let next = i.next();
    match op {
        // Each shared stack routine already has the same guarded WRAM
        // operation. Keep scalar bus order on crossings and opaque mappings.
        0xcd if compact => format!("cold_call(ctx,{},{next});", i.value),
        0xc9 if compact => String::from("cold_ret(ctx);"),
        0xc0 | 0xc8 | 0xd0 | 0xd8 if compact => {
            let cond = COND[usize::from(op >> 3 & 3)];
            format!("if {cond}{{cold_ret_cc(ctx);return 1;}}jump(ctx,{next},8);")
        }
        0xc0 | 0xc8 | 0xd0 | 0xd8 => {
            let cond = COND[usize::from(op >> 3 & 3)];
            format!("if {cond}{{if (*ctx).sp.wrapping_sub(0xc000)<=8190 && (*ctx).wram_bank==1 && \
                reserve(ctx,20){{(*ctx).pc=stack_load(ctx);}}else{{gbrt_timed_ret_cc(ctx);}}return 1;}}\
                jump(ctx,{next},8);")
        }
        0xcd => {
            format!("if (*ctx).sp.wrapping_sub(0xc002)<=8190 && (*ctx).wram_bank==1 && reserve(ctx,\
                24){{stack_store(ctx,{next});(*ctx).pc={0};}}else{{gbrt_timed_call(ctx,{0},{next});}}",i.value)
        }
        0xc9 => String::from(
            "if (*ctx).sp.wrapping_sub(0xc000)<=8190 && (*ctx).wram_bank==1 && reserve(ctx,\
                16){(*ctx).pc=stack_load(ctx);}else{gbrt_timed_ret(ctx);}",
        ),
        _ => access(i, mode),
    }
}
fn access(i: Instruction, mode: Mode) -> String {
    let op = i.op;
    let hl = PAIR[2];
    let a = REG[7];
    let next = i.next();
    let src = REG[usize::from(op & 7)];
    let dst = REG[usize::from((op >> 3) & 7)];
    let pair = PAIR[usize::from((op >> 4) & 3)];
    match op {
        // Direct WRAM and ROM have no I/O side effects inside a reserved
        // interval. The shared helper retains the original timed fallback.
        0xfa if mode == Mode::Resident && matches!(i.value, 0..=0x7fff | 0xc000..=0xdfff) => {
            format!("{a}=load(ctx,{},16);(*ctx).pc={next};", i.value)
        }
        0xea if mode == Mode::Resident && (0xc000..=0xdfff).contains(&i.value) => {
            format!("store(ctx,{},{a},16);(*ctx).pc={next};", i.value)
        }
        0x0a | 0x1a => format!("{a}=load(ctx,{pair},8);(*ctx).pc={next};"),
        0x02 | 0x12 => format!("store(ctx,{pair},{a},8);(*ctx).pc={next};"),
        0x46 | 0x4e | 0x56 | 0x5e | 0x66 | 0x6e | 0x7e => {
            format!("{dst}=load(ctx,{hl},8);(*ctx).pc={next};")
        }
        0x70..=0x75 | 0x77 => format!("store(ctx,{hl},{src},8);(*ctx).pc={next};"),
        0x80..=0xbf if src.is_empty() => {
            let name =
                ["add", "adc", "sub", "sbc", "and", "xor", "or", "cp"][usize::from((op >> 3) & 7)];
            format!(
                "let x={hl};if x.wrapping_sub(0xc000)<8192 && (*ctx).wram_bank==1 && reserve(ctx,\
                8){{gb_{name}8(ctx,*(*ctx).wram.add(usize::from(x-0xc000)));}}else{{gb_{name}8(ctx,\
                gbrt_timed_bus_read8(ctx,{hl},7));}}(*ctx).pc={next};"
            )
        }
        // INVARIANT: partition admits only instructions with an available profile lowering.
        _ => profile_lower(i)
            .expect("page instruction lowering")
            .replace("gb_tick(ctx,", "advance(ctx,")
            .replace("gbrt_timed_jump(ctx,", "jump(ctx,"),
    }
}
