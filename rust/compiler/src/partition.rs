//! Keep the host compiler's match expressions bounded even for dense scans.
use super::{lower, BTreeMap, Instruction, Site};
use crate::text::SourceText;

pub fn emit(entries: impl IntoIterator<Item = Instruction>) -> (String, usize) {
    let ops: BTreeMap<_, _> = entries
        .into_iter()
        .filter_map(|i| Some((i.site, (i, lower(i)?))))
        .collect();
    let mut out = String::from(DISPATCH);
    emit_body(&mut out, &ops);
    (out, ops.len())
}

const DISPATCH: &str =
    "#[no_mangle]\npub unsafe extern \"C\" fn extra_rom(ctx:*mut GBContext,bank:u32,\
    addr:u32)->i32 {\n";

fn emit_body(out: &mut String, ops: &BTreeMap<Site, (Instruction, String)>) {
    out.push_str("let mut key=bank<<16|addr;\nloop {match key {\n");
    for (site, (i, code)) in ops {
        let next = Site {
            bank: site.bank,
            pc: i.next(),
        };
        let chain = i.target().is_none()
            && !matches!(i.op, 0xc0 | 0xc8 | 0xc9 | 0xd0 | 0xd8 | 0xd9 | 0xe9)
            && ops.contains_key(&next);
        out.emit_line(format_args!("{}=>{{{code}", site.key()));
        if chain {
            out.emit_line(format_args!("if (*ctx).safe_ticks!=0 && (*ctx).halted==0 && \
                !gb_stop_or_step(ctx) && (*ctx).pc=={} && gb_resolve_rom_bank(ctx,(*ctx).pc) as u32==bank \
                {{key={};continue;}}",next.pc,next.key()));
        }
        out.push_str("return 1;}\n");
    }
    out.push_str("_=>return 0,\n}}}\n");
}

/// Each helper handles one 256-byte physical page. Re-entering the dispatcher
/// at a page boundary rechecks the bank and scheduling guards.
pub fn emit_partitioned(entries: Vec<Instruction>) -> (String, usize) {
    let mut sorted = entries;
    sorted.sort_unstable_by_key(|i| i.site);
    let mut functions = String::new();
    let mut dispatch = String::from(DISPATCH);
    dispatch.push_str("match (bank<<16|addr)>>8 {\n");
    let mut count = 0;
    for group in sorted.chunk_by(|a, b| a.site.key() >> 8 == b.site.key() >> 8) {
        let page = group[0].site.key() >> 8;
        let ops: BTreeMap<_, _> = group
            .iter()
            .copied()
            .filter_map(|i| Some((i.site, (i, lower(i)?))))
            .collect();
        if ops.is_empty() {
            continue;
        }
        count += ops.len();
        if ops.len() == 256 && ops.values().all(|(i, _)| i.op == 0) {
            // One NOP per call, including the same four ticks and next PC.
            dispatch.emit_line(format_args!(
                "{page}=>{{(*ctx).pc=addr as u16+1;gb_tick(ctx,4);1}},"
            ));
        } else {
            dispatch.emit_line(format_args!("{page}=>page_{page}(ctx,bank,addr),"));
            functions.emit_line(format_args!(
                "#[inline(never)] unsafe fn page_{page}(ctx:*mut GBContext,\
                bank:u32,addr:u32)->i32 {{"
            ));
            emit_body(&mut functions, &ops);
        }
    }
    dispatch.push_str("_=>0,\n}}\n");
    dispatch.push_str(&functions);
    (dispatch, count)
}

#[test]
fn dense_and_sparse_pages_preserve_holes() {
    let rom = vec![0; 32768];
    let mut entries: Vec<_> = (0..512)
        .filter(|&pc| pc != 300)
        .map(|pc| Site { bank: 0, pc }.decode(&rom).unwrap())
        .collect();
    entries.reverse();
    let (body, total) = emit_partitioned(entries);
    assert_eq!(total, 511);
    assert!(body.contains("0=>{(*ctx).pc=addr as u16+1"));
    assert!(body.contains("1=>page_1(ctx,bank,addr)"));
    assert!(!body.contains("300=>"));
    assert!(body.contains("301=>"));
}
