use super::{symbol, Graph, Layout, Mode, Policy, Site};
use crate::text::SourceText;
impl Layout {
    pub(super) fn compile(
        &self,
        rom: &[u8],
        graph: &Graph,
        counts: &str,
    ) -> Result<(String, usize, String), String> {
        let (mut code, n, asm) =
            super::super::compile(rom, graph, counts, &Policy::All, Some(self))?;
        let mut template = self.template(rom); // Code copied to HRAM is mutable. Only use the decoded source
                                               // after checking the live bytes, and retain normal timed DMA handling.
        for (&pc, &offset) in &self.ram {
            let name = symbol(Site { bank: 0, pc });
            let value = rom[offset + 1];
            code.emit_line(format_args!(r#"#[no_mangle] #[inline(never)] unsafe fn {name}(ctx:*mut GBContext)->bool{{
                s3_leave(ctx);
                if (*ctx).halt_bug!=0 || gbrt_match_hram_bytes(ctx,{pc},rom_data.add({offset}),10)==0{{return false}}
                (*ctx).af.bytes_mut().a={value};
                (*ctx).pc={};gb_tick(ctx,8);
                if !gb_stop_or_step(ctx){{gbrt_try_execute_hram_stub(ctx,(*ctx).pc);}}
                true
            }}"#,pc+2));
            template=template.replace("} else if gbrt_try_execute_hram_stub", &format!("}} else if pc=={pc} \
                && {name}(ctx) {{if gb_stop_or_step(ctx){{break;}}continue;}} else if gbrt_try_execute_hram_stub"));
        }
        Ok((template + &code, n, asm))
    }
    fn template(&self, rom: &[u8]) -> String {
        let mut template = crate::cartridge_template(rom.len());
        // Single-owner runtime. One nested call bounds target stack usage.
        template.push_str("\nstatic mut NESTED:bool=false;\n");
        // Keep rare scalar paths small without penalizing hot paths.
        template.push_str(
            r#"
#[inline(never)] unsafe fn cold_advance(ctx:*mut GBContext,n:u32){advance(ctx,n)}
#[inline(never)] unsafe fn cold_jump(ctx:*mut GBContext,to:u16,n:u8){jump(ctx,to,n)}
#[inline(never)] unsafe fn cold_load(ctx:*mut GBContext,a:u16,n:u8)->u8{load(ctx,a,n)}
#[inline(never)] unsafe fn cold_store(ctx:*mut GBContext,a:u16,value:u8,n:u8){store(ctx,a,value,n)}
"#,
        );
        if self.mode == Mode::Resident {
            template.push_str(r#"
// Keep the one-level nested dispatch guard in a single instruction-RAM copy.
// A zero bank denotes the fixed window, never a switched mapping test.
#[inline(never)] unsafe fn cold_nested(ctx:*mut GBContext, callee:unsafe extern "C" fn(*mut GBContext),
    target_bank:u16, return_bank:u16, next:u16)->bool {
    let mapped=|bank:u16| bank==0 || u16::from(((*ctx).rom_bank_low&127).max(1)&63)==bank;
    if NESTED || (*ctx).safe_ticks==0 || !mapped(target_bank) { return false; }
    NESTED=true;
    callee(ctx);
    NESTED=false;
    (*ctx).pc==next && (*ctx).safe_ticks!=0 && !gb_stop_or_step(ctx) && (*ctx).halted==0 && mapped(return_bank)
}
"#);
        }
        if matches!(self.mode, Mode::Compact | Mode::Resident) {
            template.push_str(r#"
#[inline(never)] unsafe fn cold_call(ctx:*mut GBContext,to:u16,next:u16){gbrt_timed_call(ctx,to,next)}
#[inline(never)] unsafe fn cold_ret(ctx:*mut GBContext){gbrt_timed_ret(ctx)}
#[inline(never)] unsafe fn cold_ret_cc(ctx:*mut GBContext){gbrt_timed_ret_cc(ctx)}
"#);
            // Keep shared bus paths near the timed CPU helpers. Code and
            // constants are independent of the cartridge and training route.
            template = template.replace(
                "#[inline(never)] unsafe fn cold_",
                "#[cfg_attr(target_arch=\"xtensa\",link_section=\".iram1\")] #[inline(never)] unsafe fn cold_",
            );
        }
        template
    }
}
