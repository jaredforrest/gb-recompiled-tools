//! Profile counts guide allocation only. Every operation and loop proof is
//! derived from the cartridge, never from register values in a trace.
use super::*;
pub mod discover;
pub mod functions;
mod leaf;
mod registers;
mod trace;
use functions::{Layout, Mode};
use std::collections::BTreeSet;
type Graph = BTreeMap<Site, Instruction>;

pub fn select(rom: &[u8], counts: &str, limit: usize) -> Result<Graph, String> {
    if rom.len() < 32768 || !rom.len().is_multiple_of(16384) {
        return Err("incomplete ROM".into());
    }
    let mut sorted = Vec::new();
    let mut seen = BTreeSet::new();
    for row in counts.lines() {
        let (weight, addr) = row.split_once(' ').ok_or("missing count")?;
        let (b, p) = addr.split_once(':').ok_or("missing bank")?;
        let site = Site {
            bank: u16::from_str_radix(b, 16).map_err(|_| "bad bank")?,
            pc: u16::from_str_radix(p, 16).map_err(|_| "bad address")?,
        };
        if site.pc >= 0x8000 || usize::from(site.bank) >= rom.len() / 16384 || !seen.insert(site) {
            return Err(format!("invalid or duplicate site {addr}"));
        }
        sorted.push((
            std::cmp::Reverse(weight.parse::<u64>().map_err(|_| "bad frequency")?),
            site,
        ));
    }
    sorted.sort_unstable();
    let mut result = Graph::new();
    for (_, site) in sorted.into_iter().take(limit) {
        if let Some(i) = site.decode(rom) {
            result.insert(site, i);
        }
    }
    if result.is_empty() {
        return Err("empty profile".into());
    }
    Ok(result)
}

fn window(rom: &[u8], site: Site) -> &[u8] {
    let base = usize::from(site.bank) * 16384;
    &rom[base + usize::from(site.pc % 16384)..base + 16384]
}
fn accelerator(bytes: &[u8], pc: u16) -> String {
    if let Some(h) = patterns::hook(bytes, pc) {
        return h;
    }
    match bytes {
        [0x00, 0x00, 0x00, 0x1b, 0x7a, 0xb3, 0x20, 0xf8, ..] => "batch_counter(ctx,0);",
        [0x7a, 0x22, 0x0b, 0x78, 0xb1, 0x20, 0xf9, ..] => "batch_counter(ctx,1);",
        [0xf0, 0x44, 0xbd, 0x20, 0xfb, ..] => "gb_loop_poll(ctx);",
        [0xf0, 0x44, 0xfe, n, 0x20, 0xfa, ..] if *n >= 144 => {
            return format!("gb_poll_constant(ctx,{n});")
        }
        [0xbd, 0xc8, 0x70, 0x19, 0x18, 0xfa, ..] => "gb_loop_stride(ctx);",
        [0x2a, 0x12, 0x13, 0x0d, 0x20, 0xfa, ..] => "gb_loop_copy8(ctx);",
        [0x2a, 0x12, 0x13, 0x0b, 0x79, 0xb0, 0x20, 0xf8, ..] => "gb_loop_copy16(ctx);",
        [0x1a, 0x13, 0x22, 0x0d, 0x20, 0xfa, ..] => "global_transfer(ctx,0,0);",
        [0xaf, 0x22, 0x0b, 0x78, 0xb1, 0x20, 0xf9, ..] => "global_transfer(ctx,1,0);",
        [0x2a, 0xfe, 0xff, 0x28, _, 0xb8, 0x2a, 0x20, 0xf7, ..] => "s3_scan_pairs(ctx);",
        [0x21, lo, hi, 0xaf, 0xb6, 0x23, 0xb6, 0x23, 0x23, 0xb6, 0x20, 0xf4, ..] => {
            let addr = u16::from_le_bytes([*lo, *hi]);
            if (0xc000..=0xdffc).contains(&addr) {
                return format!(
                    "if poll_bytes(ctx,{}){{(*ctx).pc={};pc={};hit=1;continue;}}",
                    addr - 0xc000,
                    pc + 12,
                    pc + 12
                );
            }
            ""
        }
        _ => "",
    }
    .into()
}
fn profile_lower(i: Instruction) -> Option<String> {
    let next = i.next();
    let code = match i.op {
        0x76 => format!("gbrt_execute_halt(ctx,{next},4);return 1;"),
        0xf3 => format!("(*ctx).ime=0;(*ctx).ime_pending=0;(*ctx).pc={next};advance(ctx,4);"),
        0xfb => format!("(*ctx).ime_pending=1;(*ctx).pc={next};gb_tick(ctx,4);"),
        _ => return lower(i),
    };
    Some(code)
}
fn control(i: Instruction) -> bool {
    i.target().is_some()
        || matches!(
            i.op,
            0x76 | 0xf3 | 0xfb | 0xc0 | 0xc8 | 0xc9 | 0xd0 | 0xd8 | 0xd9 | 0xe9
        )
}
fn writes(i: Instruction) -> bool {
    matches!(i.op,0x02|0x12|0x22|0x32|0x34..=0x36|0x70..=0x77|0xc5|0xd5|0xe5|0xf5|0xe2|0xe0|0xea)
        || (i.op == 0xcb && i.value & 7 == 6 && i.value >> 6 != 1)
}
fn plain(i: Instruction) -> Option<(String, u32)> {
    let n = i.value;
    let a = REG[7];
    // The fixed window stays mapped across this MBC3 bank write.
    if i.op == 0xea && i.site.pc < 0x4000 && (0x2000..0x4000).contains(&n) {
        return Some((format!("(*ctx).rom_bank_low={a}&127;(*ctx).rom_bank=u16::from((*ctx).rom_bank_low.max(1)&63);"),16));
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
            ("let v=stack_load(ctx);(*ctx).af.word=v&0xfff0;(*ctx).f_z=(v>>7) as u8&1;(*ctx).f_n=(v>>6) as u8&1;(*ctx).f_h=(v>>5) as u8&1;(*ctx).f_c=(v>>4) as u8&1;".into(),12)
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
            write!(
                guard,
                "if ((*ctx).rom_bank_low&127).max(1)&63!={}{{return 1;}}",
                i.site.bank
            )
            .unwrap();
        }
    }
    guard
}
fn scalar(i: Instruction, mode: Mode) -> String {
    let compact = matches!(mode, Mode::Compact | Mode::Resident);
    let op = i.op;
    let hl = PAIR[2];
    let a = REG[7];
    let next = i.next();
    let src = REG[usize::from(op & 7)];
    let dst = REG[usize::from((op >> 3) & 7)];
    let pair = PAIR[usize::from((op >> 4) & 3)];
    let raw = match op {
        // Each shared stack routine already has the same guarded WRAM
        // operation. Keep scalar bus order on crossings and opaque mappings.
        0xcd if compact => format!("cold_call(ctx,{},{next});",i.value),
        0xc9 if compact => String::from("cold_ret(ctx);"),
        0xc0 | 0xc8 | 0xd0 | 0xd8 if compact => {
            let cond = COND[usize::from(op >> 3 & 3)];
            format!("if {cond}{{cold_ret_cc(ctx);return 1;}}jump(ctx,{next},8);")
        }
        0xc0 | 0xc8 | 0xd0 | 0xd8 => {
            let cond = COND[usize::from(op >> 3 & 3)];
            format!("if {cond}{{if (*ctx).sp.wrapping_sub(0xc000)<=8190 && (*ctx).wram_bank==1 && reserve(ctx,20){{(*ctx).pc=stack_load(ctx);}}else{{gbrt_timed_ret_cc(ctx);}}return 1;}}jump(ctx,{next},8);")
        }
        // Direct WRAM and ROM have no I/O side effects inside a reserved
        // interval. The shared helper retains the original timed fallback.
        0xfa if mode == Mode::Resident && matches!(i.value, 0..=0x7fff | 0xc000..=0xdfff) =>
            format!("{a}=load(ctx,{},16);(*ctx).pc={next};",i.value),
        0xea if mode == Mode::Resident && (0xc000..=0xdfff).contains(&i.value) =>
            format!("store(ctx,{},{a},16);(*ctx).pc={next};",i.value),
        0x0a | 0x1a => format!("{a}=load(ctx,{pair},8);(*ctx).pc={next};"),
        0x02 | 0x12 => format!("store(ctx,{pair},{a},8);(*ctx).pc={next};"),
        0x46 | 0x4e | 0x56 | 0x5e | 0x66 | 0x6e | 0x7e => format!("{dst}=load(ctx,{hl},8);(*ctx).pc={next};"),
        0x70..=0x75 | 0x77 => format!("store(ctx,{hl},{src},8);(*ctx).pc={next};"),
        0x76 => return profile_lower(i).unwrap(),
        0xcd => {
            format!("if (*ctx).sp.wrapping_sub(0xc002)<=8190 && (*ctx).wram_bank==1 && reserve(ctx,24){{stack_store(ctx,{next});(*ctx).pc={0};}}else{{gbrt_timed_call(ctx,{0},{next});}}",i.value)
        }
        0xc9 => {
            String::from("if (*ctx).sp.wrapping_sub(0xc000)<=8190 && (*ctx).wram_bank==1 && reserve(ctx,16){(*ctx).pc=stack_load(ctx);}else{gbrt_timed_ret(ctx);}")
        }
        0x80..=0xbf if src.is_empty() => {
            let name = ["add","adc","sub","sbc","and","xor","or","cp"][usize::from((op >> 3) & 7)];
            format!("let x={hl};if x.wrapping_sub(0xc000)<8192 && (*ctx).wram_bank==1 && reserve(ctx,8){{gb_{name}8(ctx,*(*ctx).wram.add(usize::from(x-0xc000)));}}else{{gb_{name}8(ctx,gbrt_timed_bus_read8(ctx,{hl},7));}}(*ctx).pc={next};")
        }
        _ => profile_lower(i).unwrap().replace("gb_tick(ctx,","advance(ctx,").replace("gbrt_timed_jump(ctx,","jump(ctx,")
    };
    format!("{{{raw}{}}}", end_check(i))
}
// A dynamic address is guarded at run entry, before any register writes.
// Only the first operation can use this guard. Later indirect operations
// must start a fresh run because the pointer may have changed.
fn memory_prefix(i: Instruction) -> Option<(String, String, u32)> {
    let op = i.op;
    let a = REG[7];
    let pair = match op {
        0x02 | 0x0a => PAIR[0],
        0x12 | 0x1a => PAIR[1],
        _ => PAIR[2],
    };
    let r = usize::from(op >> 3 & 7);
    let body = match op {
        0x02 | 0x12 | 0x22 | 0x32 => format!("*cell={a};"),
        0x0a | 0x1a | 0x2a | 0x3a => format!("{a}=*cell;"),
        0x46 | 0x4e | 0x56 | 0x5e | 0x66 | 0x6e | 0x7e => format!("{}=*cell;", REG[r]),
        0x70..=0x75 | 0x77 => format!("*cell={};", REG[usize::from(op & 7)]),
        0x36 => format!("*cell={};", i.value),
        0x34 => "*cell=gb_inc8(ctx,*cell);".into(),
        0x35 => "*cell=gb_dec8(ctx,*cell);".into(),
        0x80..=0xbf if op & 7 == 6 => {
            let name = ["add", "adc", "sub", "sbc", "and", "xor", "or", "cp"][r];
            format!("gb_{name}8(ctx,*cell);")
        }
        _ => return None,
    };
    let update = match op {
        0x22 | 0x2a => format!("{pair}+=1;"),
        0x32 | 0x3a => format!("{pair}-=1;"),
        _ => String::new(),
    };
    Some((
        format!("{pair}.wrapping_sub(0xc000)<8192 && "),
        format!("let cell=(*ctx).wram.add(usize::from({pair}-0xc000));{body}{update}"),
        if matches!(op, 0x34..=0x36) { 12 } else { 8 },
    ))
}

// Bound the whole stack span before using direct loads. SP assignment
// closes the run. If even one instruction might cross the event window,
// preserve the scalar instruction boundaries for the entire group.
fn emit_run(
    candidate: &mut usize,
    run: &[Instruction],
    out: &mut String,
    layout: Option<&Layout>,
    tail: Option<Instruction>,
) {
    let mode = layout.map_or(Mode::Standard, |l| l.mode);
    let mut index = 0;
    while index < run.len() {
        let start = index;
        let mut delta = 0i32;
        let mut low = 0i32;
        let mut high = 0i32;
        let mut ram = false;
        let mut total = 0;
        let mut fast = String::new();
        let mut address_guard = String::new();
        if cfg!(feature = "wram-fusion")
            && mode == Mode::Resident
            // Preserve probe numbering when adding direct tails.
            && (index + 1 < run.len() || tail.is_some_and(|i| !matches!(i.op, 0x18 | 0xc3)))
        {
            if let Some((guard, access, cost)) = memory_prefix(run[index]) {
                address_guard = guard;
                fast = access;
                total = cost;
                ram = true;
                index += 1;
            }
        }
        while index < run.len() {
            let Some((code, t)) = plain(run[index]) else {
                break;
            };
            let i = run[index];
            if matches!(i.op, 0x31 | 0x33 | 0x3b | 0xe8 | 0xf9) && (low < 0 || high > 0) {
                break;
            }
            match i.op {
                0xc5 | 0xd5 | 0xe5 | 0xf5 => {
                    delta -= 2;
                    low = low.min(delta);
                }
                0xc1 | 0xd1 | 0xe1 | 0xf1 => {
                    delta += 2;
                    high = high.max(delta);
                }
                0xfa | 0xea if (0xd000..0xe000).contains(&i.value) => ram = true,
                _ => {}
            }
            total += t;
            fast.push_str(&code);
            index += 1;
            if matches!(i.op, 0x31 | 0x33 | 0x3b | 0xe8 | 0xf9) {
                break;
            }
        }
        if start == index {
            out.push_str(&scalar(run[index], mode));
            index += 1;
        } else if index == start + 1
            && !(index == run.len() && tail.is_some())
            && !matches!(
                run[start].op,
                0xf0 | 0xfa | 0xe0 | 0xea | 0xc1 | 0xd1 | 0xe1 | 0xf1 | 0xc5 | 0xd5 | 0xe5 | 0xf5
            )
        {
            out.push_str(&scalar(run[start], mode));
        } else {
            // Count only guards actually emitted by the unrestricted probe.
            // A rejected prefix consumes one scalar instruction. Reconsider
            // the suffix normally so it can still use register promotion.
            if !address_guard.is_empty() {
                let site = *candidate;
                *candidate += 1;
                if let Some(mask) = layout.and_then(|l| l.fusion.as_ref()) {
                    if !mask.get(site).copied().unwrap_or(false) {
                        out.push_str(&scalar(run[start], mode));
                        index = start + 1;
                        continue;
                    }
                }
            }
            let address_guard_free = address_guard.is_empty();
            let mut guard = address_guard;
            if guard.is_empty() && layout.is_some() {
                if let Some(body) = registers::lower(&run[start..index]) {
                    fast = body;
                }
            }
            if low < 0 || high > 0 {
                write!(
                    guard,
                    "(*ctx).sp.wrapping_sub({})<={} && ",
                    0xc000 - low,
                    8192 + low - high
                )
                .unwrap();
                ram = true;
            }
            if ram {
                guard.push_str("(*ctx).wram_bank==1 && ")
            }
            // A hot conditional tail can consume the same event window.
            // Reserve the taken cost before touching any state. Untaken
            // JR/JP costs four fewer dots. Leave the scalar branch below
            // intact for delayed EI, stepping and short windows.
            if let Some(branch) = tail.filter(|_| index == run.len()) {
                let cost = total + if branch.op < 0x40 { 12 } else { 16 };
                let cond = COND[usize::from(branch.op >> 3 & 3)];
                let target = branch.target().unwrap();
                let next = branch.next();
                if matches!(branch.op, 0x18 | 0xc3) {
                    // Direct JR and JP always pay the taken cost. Keep
                    // the scalar sequence and checked jump on failure.
                    writeln!(
                        out,
                        "if {guard}!gb_stop_or_step(ctx) && reserve(ctx,{cost}){{{fast}
                        pc={target};(*ctx).pc=pc;continue;
                        }}else{{"
                    ).unwrap();
                } else {
                    writeln!(
                        out,
                        "if {guard}!gb_stop_or_step(ctx) && reserve(ctx,{cost}){{{fast}
                        pc=if {cond}{{{target}}}else{{(*ctx).safe_ticks+=4;{next}}};
                        (*ctx).pc=pc;continue;
                        }}else{{"
                    ).unwrap();
                }
            } else {
                writeln!(
                    out,
                    "if {guard}reserve(ctx,{total}){{{fast}(*ctx).pc={};}}else{{",
                    run[index - 1].next()
                )
                .unwrap();
            }
            // Separate the rare event-boundary path from the hot frame.
            // A true result propagates the original instruction side exit.
            // Leave speculative address failures inline. Short runs pay
            // a higher relative call cost, so measure them separately.
            let multi = index - start >= 2;
            let outline = layout.is_some_and(|l| {
                (l.mode == Mode::Outline && multi)
                    || (cfg!(feature = "outline-resident")
                        && (multi || cfg!(feature = "outline-single"))
                        && l.mode == Mode::Resident
                        && l.fusion.is_some()
                        && address_guard_free)
            });
            if outline {
                out.push_str("#[cold] #[inline(never)] unsafe fn slow(ctx:*mut GBContext)->bool{");
            }
            for &i in &run[start..index] {
                let op = scalar(i, mode);
                if outline {
                    out.push_str(&op.replace("return 1;", "return true;"))
                } else {
                    out.push_str(&op)
                }
            }
            if outline {
                out.push_str("false}if slow(ctx){return 1;}");
            }
            out.push_str("}\n");
        }
    }
}

// Register counters and buffer scans are poor candidates for an 8 KiB
// comparison. Restrict the detector to bounded call-and-poll back edges.
// This selects probes only. The runtime still proves the fixed point.
fn polls_memory(rom: &[u8], i: Instruction) -> bool {
    let Some(target) = i.target() else {
        return false;
    };
    if target >= i.site.pc || target >> 14 != i.site.pc >> 14 || i.site.pc - target > 128 {
        return false;
    }
    let mut s = Site {
        bank: i.site.bank,
        pc: target,
    };
    let (mut calls, mut reads) = (false, false);
    let mut last = 0;
    while s.pc < i.site.pc {
        let Some(ins) = s.decode(rom) else {
            return false;
        };
        last = ins.op;
        calls |= matches!(ins.op, 0xcd | 0xc4 | 0xcc | 0xd4 | 0xdc);
        reads |= matches!(ins.op, 0xf0 | 0xf2 | 0xfa);
        s.pc = ins.next();
    }
    // A comparison against an immediate is typically a bounded counter.
    s.pc == i.site.pc && calls && reads && last != 0xfe
}
/// The runtime checks the active MBC3 mapping before page dispatch.
/// A block may have several entry points. Unknown entries go through the
/// interpreter, including an interrupt return into the middle of a run.
pub fn generate(rom: &[u8], graph: &Graph) -> (String, usize) {
    emit_pages(rom, graph, &BTreeMap::new(), None, None, &mut String::new()).expect("no profile")
}

pub enum Policy {
    All,
    Train,
    Measured(BTreeSet<u32>),
}
impl Policy {
    pub fn measured(report: &str) -> Result<Self, String> {
        let mut keep = BTreeSet::new();
        for row in report.lines() {
            let values = row
                .split_whitespace()
                .map(str::parse::<u64>)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "invalid path counts")?;
            let [site, attempts, completed, ticks] = values[..] else {
                return Err("expected four columns".into());
            };
            if completed > attempts || site > u32::MAX.into() {
                return Err("invalid path data".into());
            }
            if completed >= 1000 && ticks / attempts >= 80 {
                keep.insert(site as u32);
            }
        }
        eprintln!("{} paths passed the training gate", keep.len());
        Ok(Self::Measured(keep))
    }
}
pub fn native(
    rom: &[u8],
    graph: &Graph,
    counts: &str,
    policy: &Policy,
) -> Result<(String, usize, String), String> {
    compile(rom, graph, counts, policy, None)
}
fn compile(
    rom: &[u8],
    graph: &Graph,
    counts: &str,
    policy: &Policy,
    layout: Option<&Layout>,
) -> Result<(String, usize, String), String> {
    let mut weights = BTreeMap::new();
    for row in counts.lines() {
        let (n, addr) = row.split_once(' ').ok_or("bad count")?;
        let (bank, pc) = addr.split_once(':').ok_or("bad site")?;
        weights.insert(
            Site {
                bank: u16::from_str_radix(bank, 16).map_err(|_| "bank")?,
                pc: u16::from_str_radix(pc, 16).map_err(|_| "pc")?,
            },
            n.parse::<u64>().map_err(|_| "count")?,
        );
    }
    let mut loops = BTreeSet::new();
    let mut exits = BTreeSet::new();
    let mut occupied = BTreeSet::new();
    for i in graph.values() {
        if !accelerator(window(rom, i.site), i.site.pc).is_empty() {
            occupied.insert(i.site);
        }
        if let Some(pc) = i
            .target()
            .filter(|&x| x <= i.site.pc && x >> 14 == i.site.pc >> 14)
        {
            let entry = Site { pc, ..i.site };
            if let Some(&n) = weights.get(&entry) {
                if n >= 500
                    && !polls_memory(rom, *i)
                    && !matches!(i.op, 0xcd | 0xc4 | 0xcc | 0xd4 | 0xdc)
                {
                    loops.insert((std::cmp::Reverse(n), entry, i.site.pc));
                }
            }
        }
    }
    let mut asm = String::new();
    let mut hooks = BTreeMap::new();
    for &i in graph.values() {
        if i.op != 0xcd || i.value >= 0x8000 || (i.value >= 0x4000 && i.site.bank == 0) {
            continue;
        }
        let target = Site {
            bank: if i.value < 0x4000 { 0 } else { i.site.bank },
            pc: i.value,
        };
        if let [0xf0, n, 0xa7, 0xc8, ..] = window(rom, target) {
            if (128..255).contains(n) {
                let slot = n - 128;
                let next = i.next();
                hooks.insert(i.site,format!("if (*ctx).sp.wrapping_sub(0xc002)<=8190 && (*ctx).wram_bank==1 && *(*ctx).hram.add({slot})==0 && reserve(ctx,60){{stack_store(ctx,{next});(*ctx).sp+=2;(*ctx).af.bytes_mut().a=0;gb_and8(ctx,0);(*ctx).pc={next};pc={next};hit=1;continue;}}"));
                occupied.insert(i.site);
            }
        }
    }
    let mut regions = vec![];
    if let Some(plan) = layout {
        regions.extend(plan.regions.iter());
        if !plan.regions.is_empty() {
            loops.clear();
        }
    }
    let mut automatic = Vec::new();
    for (_, entry, end) in loops {
        if occupied.contains(&entry) {
            continue;
        }
        let Some(region) = xtensa::Region::discover(
            rom,
            entry,
            |_| true,
            |pc| pc < entry.pc || pc > end || occupied.contains(&Site { pc, ..entry }),
        ) else {
            continue;
        };
        if !region.sites.contains(&end)
            || region.blocks_len() > 24
            || region.assembly().lines().count() > 620
        {
            continue;
        }
        occupied.extend(region.sites.iter().map(|&pc| Site { pc, ..entry }));
        automatic.push(region);
        if hooks.len() + automatic.len() >= 64 {
            break;
        }
    }
    regions.extend(&automatic);
    for region in regions {
        let entry = region.entry;
        exits.extend(region.exits().into_iter().map(|pc| Site { pc, ..entry }));
        let name = region.name();
        let pc = entry.pc;
        let hook = format!(
            r#"#[cfg(target_arch="xtensa")] if (*ctx).safe_ticks!=0 && (*ctx).wram_bank==1 && (*ctx).ime_pending==0 && !gb_stop_or_step(ctx){{extern "C"{{fn {name}(ctx:*mut GBContext);}}{name}(ctx);if (*ctx).pc!={pc}{{pc=(*ctx).pc;hit=1;continue;}}}}"#
        );
        hooks.insert(entry, hook);
        occupied.extend(region.sites.iter().map(|&pc| Site { pc, ..entry }));
        asm.push_str(&region.assembly());
        if layout.is_none() && hooks.len() >= 64 {
            break;
        }
    }
    eprintln!("{} native regions", asm.matches(".global ").count());
    trace::install(
        graph,
        &weights,
        &mut occupied,
        &mut hooks,
        &mut exits,
        policy,
    );
    for site in exits {
        if graph.contains_key(&site) {
            hooks
                .entry(site)
                .or_insert_with(|| accelerator(window(rom, site), site.pc));
        }
    }
    let (code, n) = emit_pages(rom, graph, &hooks, Some(&weights), layout, &mut asm)?;
    Ok((code, n, asm))
}

// Without a frequency profile, keep the original entry at the start of
// the adjacent page. Equal counts only guide layout. Branch targets,
// native exits and hooks remain independent entries regardless of weight.
// Unexpected arrivals inside a fused run still use normal fallback.
fn keep_boundary(from: Site, to: Site, weights: Option<&BTreeMap<Site, u64>>) -> bool {
    if from.pc >> 9 == to.pc >> 9 {
        return false;
    }
    let Some(w) = weights else { return true };
    !matches!((w.get(&from),w.get(&to)),(Some(a),Some(b)) if a==b && *a!=0)
}

// A short chain keeps all original entry PCs and side exits. A jump
// to a later member can bypass the function's large switch. Back edges
// and exits to any other PC always re-enter the normal dispatch loop.
#[derive(Clone, Copy)]
struct Arm {
    pc: u16,
    start: usize,
    body: usize,
    end: usize,
}

fn stitch(src: &mut String, chain: &mut Vec<Arm>) {
    if chain.len() > 1 {
        let base = chain[0].start;
        let old = src.split_off(base);
        for (i, arm) in chain.iter().enumerate() {
            if i != 0 {
                src.push('|');
            }
            write!(src, "{}", arm.pc).unwrap();
        }
        src.push_str("=>{");
        for arm in chain.iter() {
            let original = &old[arm.start - base..arm.end - base];
            let (_, preamble) = original.split_once("=>{").unwrap();
            let body = &old[arm.body - base..arm.end - base];
            // Keep accelerator hooks outside the local step label. Only
            // the straight-line instruction emitter can exit to this label.
            let hooks = preamble.strip_suffix(body).unwrap();
            let step = body.strip_suffix("}\n").unwrap().replace("continue;", "break 'step;");
            writeln!(src, "if pc=={}{{{hooks}'step:{{{step}}}}}", arm.pc).unwrap();
        }
        src.push_str("continue 'page;}\n");
    }
    chain.clear();
}

fn emit_pages(
    rom: &[u8],
    graph: &Graph,
    hooks: &BTreeMap<Site, String>,
    weights: Option<&BTreeMap<Site, u64>>,
    layout: Option<&Layout>,
    asm: &mut String,
) -> Result<(String, usize), String> {
    let mut candidate = 0;
    let mut pages: BTreeMap<u32, Vec<_>> = BTreeMap::new();
    let mut count = 0;
    let mut targets = BTreeSet::new();
    for &i in graph.values() {
        if let Some(pc) = i.target() {
            // Targets from fixed ROM into switched ROM can reach any bank.
            // A direct branch within a switched window keeps its bank.
            let bank = if layout.is_some() && pc >= 0x4000 {
                i.site.bank
            } else {
                0
            };
            targets.insert((bank, pc));
            if matches!(i.op, 0xc4 | 0xcc | 0xcd | 0xd4 | 0xdc) {
                targets.insert((0, i.next()));
            }
        }
        if profile_lower(i).is_some() {
            pages
                .entry(layout.map_or_else(|| i.site.key() >> 9, |l| l.owners[&i.site].key()))
                .or_default()
                .push(i);
            count += 1;
        }
    }
    // Pair adjacent pages only for short back edges within one ROM
    // window. Keep both entry slots and cap the combined function size.
    let mut aliases = BTreeMap::new();
    let mut dispatch = if layout.is_some() {
        String::new()
    } else {
        for &i in graph.values() {
            let Some(pc) = i.target() else { continue };
            if !matches!(
                i.op,
                0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xc3 | 0xca | 0xd2 | 0xda
            ) || pc >= i.site.pc
                || i.site.pc - pc > 128
                || pc >> 14 != i.site.pc >> 14
            {
                continue;
            }
            let left = Site { pc, ..i.site }.key() >> 9;
            let right = i.site.key() >> 9;
            if left == right || aliases.contains_key(&left) || aliases.contains_key(&right) {
                continue;
            }
            if let (Some(a), Some(b)) = (pages.get(&left), pages.get(&right)) {
                if a.len() + b.len() <= 256 && a.iter().any(|op| op.site.pc == pc) {
                    let rhs = pages.remove(&right).unwrap();
                    pages.get_mut(&left).unwrap().extend(rhs);
                    aliases.insert(right, left);
                }
            }
        }
        // Physical bank and a 512-byte CPU page form a dense table index.
        // Depth three caps the number of simultaneously live page frames at four.
        let mut dispatch = String::from("#[no_mangle] pub unsafe extern \"C\" fn extra_rom(ctx:*mut GBContext,bank:u32,addr:u32)->i32{type Page=unsafe fn(*mut GBContext,u16,u8)->i32;static TABLE:&[Option<Page>]=&[");
        for bank in 0..rom.len() / 16384 {
            for slot in 0..32 {
                let key = bank * 128 + slot + if bank == 0 { 0 } else { 32 };
                let key = key as u32;
                let key = aliases.get(&key).copied().unwrap_or(key);
                if pages.contains_key(&key) {
                    write!(dispatch, "Some(page_{key}),").unwrap()
                } else {
                    dispatch.push_str("None,")
                }
            }
        }
        dispatch.push_str("];if (*ctx).halt_bug!=0||bank==0&&addr>=16384{return 0} let idx=(bank<<5)|((addr>>9)&31);if let Some(Some(f))=TABLE.get(idx as usize){f(ctx,addr as u16,3)}else{0}}");
        dispatch
    };
    let name = |key| {
        if layout.is_some() {
            functions::symbol(Site::from_key(key))
        } else {
            format!("page_{key}")
        }
    };
    let compiled: BTreeSet<_> = pages.keys().copied().collect();
    let mut src = String::new();
    let mode = layout.map_or(Mode::Standard, |l| l.mode);
    let mut entries = BTreeMap::<u32, Vec<Instruction>>::new();
    for (key, ops) in pages {
        let fun = name(key);
        if mode == Mode::Leaf
            && ops.len() == 2
            && ops.iter().all(|i| {
                !hooks.contains_key(&i.site)
                    && accelerator(window(rom, i.site), i.site.pc).is_empty()
            })
            && leaf::emit(&ops, &fun, asm)
        {
            writeln!(
                src,
                r#"#[cfg(target_arch="xtensa")] extern "C" {{fn {fun}(ctx:*mut GBContext);}}
#[cfg(target_arch="xtensa")] const _:()={{
assert!(core::mem::offset_of!(GBContext,control.stop_or_step)==24);
}};
#[cfg(not(target_arch="xtensa"))]"#
            )
            .unwrap();
        }
        if layout.is_some() && ops.len() == 1 && ops[0].op == 0xc9 {
            entries.insert(key, ops);
            writeln!(src,r#"#[no_mangle] #[inline(never)] unsafe extern "C" fn {fun}(ctx:*mut GBContext){{gbrt_timed_ret(ctx);}}"#).unwrap();
            continue;
        }
        if layout.is_some() {
            writeln!(src,r#"#[no_mangle] #[inline(never)] unsafe extern "C" fn {fun}(ctx:*mut GBContext){{let mut pc=(*ctx).pc;'page:loop{{match pc{{"#).unwrap();
        } else {
            writeln!(src,"#[inline(never)] unsafe fn {fun}(ctx:*mut GBContext,mut pc:u16,depth:u8)->i32 {{let mut hit=0;'page:loop{{match pc{{").unwrap();
        }
        let mut rare = String::new();
        let mut hot = Vec::new();
        let split = mode == Mode::Split
            && ops.len() >= 48
            && weights.is_some_and(|w| {
                ops.iter()
                    .any(|i| w.get(&i.site).copied().unwrap_or(0) >= 1000)
            });
        let profiled = layout.is_some_and(|l| l.fusion.is_some());
        let expanded = cfg!(feature = "expanded-chain") && profiled;
        let (min_ops, min_visits) = if expanded { (8, 100) } else { (16, 1000) };
        let mut chain = Vec::new();
        let mut n = 0;
        while n < ops.len() {
            let first = ops[n];
            let eligible = mode == Mode::Resident && ops.len() >= min_ops
                && weights.and_then(|w| w.get(&first.site)).copied().unwrap_or(0) >= min_visits;
            if !eligible || chain.len() == 4 {
                stitch(&mut src, &mut chain);
            }
            let arm_start = src.len();
            if layout.is_some() {
                entries.entry(key).or_default().push(first);
            }
            let pc = first.site.pc;
            let hook = hooks
                .get(&first.site)
                .cloned()
                .unwrap_or_else(|| accelerator(window(rom, first.site), pc));
            if layout.is_some() {
                writeln!(src, "{pc}=>{{").unwrap();
            } else {
                writeln!(src, "{pc}=>{{{hook}").unwrap();
            }
            // A cold entry keeps its scalar continuation. For hot runs
            // only, amortize event guards across adjacent operations.
            let cold = layout.is_some()
                && weights
                    .and_then(|w| w.get(&first.site))
                    .copied()
                    .unwrap_or(0)
                    < 100;
            if split && !cold {
                hot.push(pc);
            }
            if cold || matches!(mode, Mode::Compact | Mode::Resident) {
                src.push_str("use self::{cold_advance as advance,cold_jump as jump,cold_load as load,cold_store as store};");
            }
            if layout.is_some() {
                src.push_str(&hook);
            }
            let body = src.len();
            let start = n;
            loop {
                let i = ops[n];
                n += 1;
                if control(i)
                    || cold
                    || n == ops.len()
                    || ops[n].site.pc != i.next()
                    || keep_boundary(i.site, ops[n].site, weights)
                    || targets.contains(&(0, i.next()))
                    || targets.contains(&(i.site.bank, i.next()))
                    || hooks.contains_key(&ops[n].site)
                    || !accelerator(window(rom, ops[n].site), ops[n].site.pc).is_empty()
                {
                    break;
                }
            }
            let last = ops[n - 1];
            if matches!(
                last.op,
                0x18 | 0xc3 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xca | 0xd2 | 0xda
            ) {
                let conditional = !matches!(last.op, 0x18 | 0xc3);
                // Conditional tails can add WRAM probe sites. Keep their
                // original visit cutoff for compatibility with saved profiles.
                let threshold = if conditional { 1000 } else { min_visits };
                let fuse = mode == Mode::Resident
                    && (conditional || (cfg!(feature = "direct-tail") && profiled))
                    && weights.and_then(|w| w.get(&last.site)).copied().unwrap_or(0) >= threshold
                    && !polls_memory(rom, last);
                emit_run(&mut candidate, &ops[start..n - 1], &mut src, layout, fuse.then_some(last));
                let t = if last.op < 0x40 { 12 } else { 16 };
                let target = last.target().unwrap();
                if conditional {
                    write!(src, "if {}{{", COND[usize::from(last.op >> 3 & 3)]).unwrap()
                }
                let poll = if polls_memory(rom, last) {
                    "try_fixed_point(ctx);"
                } else {
                    ""
                };
                if mode == Mode::Link {
                    writeln!(
                        src,
                        "jump(ctx,{target},{t});if gb_stop_or_step(ctx){{return 1;}}{poll}"
                    )
                    .unwrap();
                    let linked = layout.and_then(|plan| plan.tail(last.site, target, key));
                    if let Some((callee, bank)) = linked {
                        // Link one edge per outer entry. No stack growth on
                        // cycles between owners. Failed guards resume dispatch.
                        let guard = if bank == 0 {
                            String::new()
                        } else {
                            format!("&& ((*ctx).rom_bank_low&127).max(1)&63=={bank}")
                        };
                        writeln!(src,"if !NESTED && (*ctx).safe_ticks!=0 && (*ctx).ime_pending==0 && (*ctx).halt_bug==0 && (*ctx).dma.active==0 && (*ctx).dma.pending==0 {guard}{{NESTED=true;{callee}(ctx);NESTED=false;}}return 1;").unwrap();
                    } else {
                        writeln!(src, "pc={target};hit=1;continue;").unwrap();
                    }
                } else {
                    writeln!(src,"jump(ctx,{target},{t});if gb_stop_or_step(ctx){{return 1;}}{poll}pc={target};hit=1;continue;").unwrap();
                }
                if conditional {
                    writeln!(src,"}}jump(ctx,{0},{1});if gb_stop_or_step(ctx){{return 1;}}pc={0};hit=1;continue;",last.next(),t-4).unwrap()
                }
            } else if cold && last.op == 0xc9 {
                // Cold blocks contain one instruction. Share the runtime's
                // checked stack path instead of expanding it at every RET.
                src.push_str("gbrt_timed_ret(ctx);");
            } else {
                emit_run(&mut candidate, &ops[start..n], &mut src, layout, None);
            }
            if matches!(last.op, 0xc4 | 0xcc | 0xd4 | 0xdc) {
                if last.value == last.next() {
                    if eligible {
                        chain.clear();
                    }
                    src.push_str("return 1;}\n");
                    if split && cold {
                        rare.push_str(&src.split_off(arm_start));
                    }
                    continue;
                }
                let next = last.next();
                writeln!(src, "if (*ctx).pc=={next} {{pc={next};hit=1;continue;}}").unwrap();
            }
            if matches!(last.op, 0xcd | 0xc4 | 0xcc | 0xd4 | 0xdc)
                && (last.value < 0x4000 || (last.site.pc >= 0x4000 && last.value < 0x8000))
            {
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
                    let callee = name(id);
                    if mode == Mode::Resident {
                        writeln!(
                            src,
                            "if !cold_nested(ctx,{callee},{bank},{},{}){{return;}}",
                            last.site.bank,
                            last.next()
                        )
                        .unwrap();
                    } else if layout.is_some() {
                        let pending = if mode == Mode::Leaf {
                            "(*ctx).ime_pending==0 && "
                        } else {
                            ""
                        };
                        writeln!(src,"if !NESTED && {pending}(*ctx).safe_ticks!=0 {guard}{{NESTED=true;{callee}(ctx);NESTED=false;if (*ctx).pc!={}||(*ctx).safe_ticks==0||gb_stop_or_step(ctx)||(*ctx).halted!=0 {back}{{return;}}}}else{{return;}}",last.next()).unwrap();
                    } else {
                        writeln!(src,"if depth>0 && (*ctx).safe_ticks!=0 {guard}{{{callee}(ctx,{},depth-1); if (*ctx).pc!={}||(*ctx).safe_ticks==0||gb_stop_or_step(ctx)||(*ctx).halted!=0 {back}{{return 1;}}}}else{{return 1;}}",last.value,last.next()).unwrap();
                    }
                } else {
                    src.push_str("return 1;");
                }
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
                writeln!(src, "pc={};hit=1;continue;", last.next()).unwrap();
            }
            src.push_str("}\n");
            if eligible {
                chain.push(Arm { pc, start: arm_start, body, end: src.len() });
                if n == ops.len() || ops[n].site.pc != last.next()
                    || matches!(last.op, 0xc3 | 0x18 | 0xc9 | 0xd9 | 0xe9)
                {
                    stitch(&mut src, &mut chain);
                }
            }
            if split && cold {
                rare.push_str(&src.split_off(arm_start));
            }
        }
        if layout.is_some() {
            if rare.is_empty() || hot.is_empty() {
                src.push_str(&rare);
                src.push_str("_=>return,} pc=(*ctx).pc; } }\n");
            } else {
                let targets = hot.iter().map(u16::to_string).collect::<Vec<_>>().join("|");
                let arms = rare
                    .replace("return 1;", "return None;")
                    .replace("return;", "return None;");
                writeln!(src,r#"_=>{{
                    #[cold] #[inline(never)] unsafe fn rare(ctx:*mut GBContext,mut pc:u16)->Option<u16>{{
                        'page:loop{{match pc{{{arms}
                        {targets}=>return Some(pc),_=>return None,}}pc=(*ctx).pc;}}
                    }}
                    match rare(ctx,pc){{Some(next)=>{{pc=next;continue;}},None=>return,}}
                }} }}pc=(*ctx).pc; }} }}"#).unwrap();
            }
        } else {
            src.push_str("_=>return hit,} hit=1;pc=(*ctx).pc; } }\n");
        }
    }
    if let Some(plan) = layout {
        dispatch = plan.dispatch(&entries, rom);
        // Page templates return a progress flag for unknown entries. Body
        // lookups already checked the entry, so the optimized ABI is void.
        src = src.replace("return 1;", "return;").replace("hit=1;", "");
    }
    if let Some(mask) = layout.and_then(|l| l.fusion.as_ref()) {
        if mask.len() != candidate {
            return Err(format!("expected {candidate} WRAM counts, got {}", mask.len()));
        }
    }
    Ok((dispatch + &src, count))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundary_requires_positive_equal_counts() {
        let a = Site { pc: 511, bank: 0 };
        let b = Site { pc: 512, bank: 0 };
        assert!(keep_boundary(a, b, None));
        for (left, right, keep) in [(1, 1, false), (0, 0, true), (2, 1, true), (1, 2, true)] {
            let w = BTreeMap::from([(a, left), (b, right)]);
            assert_eq!(keep_boundary(a, b, Some(&w)), keep);
        }
    }

    #[test]
    fn weight_then_physical_address() {
        let rom = vec![0; 49152];
        let a = select(&rom, "2 02:4000\n2 01:4000\n1 00:0100", 1).unwrap();
        let b = select(&rom, "1 00:0100\n2 01:4000\n2 02:4000", 1).unwrap();
        assert_eq!(
            a.keys().next(),
            Some(&Site {
                bank: 1,
                pc: 0x4000
            })
        );
        assert_eq!(generate(&rom, &a), generate(&rom, &b));
        assert!(select(&rom, "bogus", 1).is_err());
        assert!(select(&rom, "1 01:4000\n2 01:4000", 1).is_err());
        assert!(select(&rom, "1 03:4000", 1).is_err());
        assert!(select(&rom, "1 01:8000", 1).is_err());
        assert!(select(&rom, "2 01:4000", 0).is_err());
    }
}

#[cfg(test)]
mod training_tests {
    use super::*;
    #[test]
    fn reject_impossible_trials_and_low_yield_paths() {
        assert!(Policy::measured("1 0 2 40").is_err());
        assert!(Policy::measured("1 2 2").is_err());
        let Policy::Measured(set) =
            Policy::measured("1 0 0 0\n2 1000 1000 79999\n3 1000 1000 80000\n4 1500 999 200000")
                .unwrap()
        else {
            unreachable!()
        };
        assert_eq!(set, BTreeSet::from([3]));
    }
}
