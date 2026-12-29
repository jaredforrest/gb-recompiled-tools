const REPEAT: &str = r##"/* INC C */
    /* 01:4560 */ FuseRegs r={.f_z=ctx->f_z};
    if (!gb_fuse_reserve(ctx,4)) break;
    ctx->pc=0x4561; goto again;
again:
/* JR NZ,-3 */
    /* 01:4561 */ if (!ctx->f_z) { gbrt_timed_jump(ctx, 0x4560, 12);"##;
const HEADER: &str = r##"#include <stdint.h>
#include <stdbool.h>
typedef struct {
    uint8_t stopped;
    uint8_t stop_mode_active;
    uint8_t halt_bug;
    uint8_t single_step_mode;
} GBContext;
static inline bool gbrt_generated_safepoint(GBContext *c){return c->stopped;}
static inline void gbrt_note_generated_direct_transition(GBContext *c){}
"##;
const SCHEDULER: &str = r##"#include <stdint.h>
#include <assert.h>
#define GB_HRAM_BASE 0xff80
#define GB_WRAMX_BASE 0xd000
typedef struct {
    uint32_t safe_ticks;
    unsigned ime_pending, wram_bank, scalar, access, pc, hl, a;
    unsigned char wram[8192],hram[127];
} GBContext;
static void gb_tick(GBContext *c,unsigned n){ c->scalar+=n; }
static void gbrt_timed_jump(GBContext *c,unsigned pc,unsigned n){
    c->scalar+=n;c->pc=pc;
}
static unsigned gb_read8(GBContext *c,unsigned addr){
    c->access=c->scalar;
    return addr==0xfffe?c->hram[126]:0xab;
}
static void gb_write8(GBContext *c,unsigned addr,unsigned value){
    c->access=c->scalar;
    if(addr>=0xc000 && addr<0xe000 && c->wram_bank==1)c->wram[addr-0xc000]=value;
}
"##;
const BUS: &str = r##"#include "cart_internal.h"
void load(GBContext *ctx) {
    gb_tick(ctx, 11);
    ctx->a = gb_read8(ctx, GB_HRAM_BASE + 0x7e);
    gb_tick(ctx, 1);
}
void store(GBContext *ctx) {
    gb_tick(ctx, 7);
    gb_write8(ctx, ctx->hl, ctx->a);
    gb_tick(ctx, 1);
}
void io(GBContext *ctx) {
    gb_tick(ctx, 11);
    ctx->a = gb_read8(ctx, GB_HRAM_BASE + 0x7f);
    gb_tick(ctx, 1);
}
void jump(GBContext *ctx) {
    gbrt_timed_jump(ctx, 0x2345, 12);
}
int main(void) {
    for(unsigned n=0;n<20;n++) for(unsigned ei=0;ei<2;ei++) {
        GBContext c={.safe_ticks=n,.ime_pending=ei};
        c.hram[126]=99;
        load(&c);
        assert(c.a==99 && c.access==((n>12&&!ei)?0:11));
        assert(n-c.safe_ticks+c.scalar==12);
        c.safe_ticks=n; c.scalar=0;
        jump(&c);
        assert(c.pc==0x2345 && n-c.safe_ticks+c.scalar==12);
        c.safe_ticks=n; c.scalar=0;
        io(&c);
        assert(c.a==0xab && c.access==11 && c.safe_ticks==n);
        for(unsigned a=0;a<65536;a++) for(unsigned b=1;b<=2;b++) {
            c.safe_ticks=n;c.scalar=c.access=0;c.hl=a;c.wram_bank=b;
            store(&c);
            unsigned direct=a>=0xc000 && a<0xe000 && b==1;
            assert(c.access==((direct && n>8 && !ei)?0:7));
            assert(n-c.safe_ticks+c.scalar==8);
            if(direct) {assert(c.wram[a-0xc000]==0xab); c.wram[a-0xc000]=0;}
        }
    }
}
"##;
const PAIRS: &str = r##"
    passed=1;
}
int main(void) {
    GBContext c={0};
    for(int i=0;i<65536;i++){
        c.stopped=i; c.single_step_mode=i>>8;
        passed=0; f(&c);
        if(passed!=(i==0)) return 1;
    }
    return 0;
}
"##;
use super::*;
use std::process::Command;
#[test]
fn bounded_loops() -> Result<()> {
    for &(name, ops, offsets) in loops::SHAPES {
        let shape = |pc: u32| {
            let mut code = String::new();
            for (op, off) in ops.iter().zip(offsets) {
                code += &format!("/* {op} */\n    /* 01:{:04x} */ ", pc + off);
            }
            if ops.last().unwrap().contains("NZ") {
                code += "if (!ctx->f_z) {\n";
            }
            format!("{code}gbrt_timed_jump(ctx, 0x{pc:x}, 12);")
        };
        let code = shape(0x4560);
        assert!(
            loops::transform(&code, &mut Default::default())?
                .contains(&format!("gb_loop_{name}(ctx)"))
        );
        for bad in [
            code.replace("0x4560", "0x4561"),
            code.replace("01:4560", "02:4560"),
            code.replacen("*/ ", "*/ extern void hook(void); ", 1),
            code.replace("01:4560", "01:4562"),
            shape(0x7ffd),
        ] {
            assert_eq!(loops::transform(&bad, &mut Default::default())?, bad);
        }
    }
    let mut counts = std::collections::BTreeMap::new();
    assert!(loops::transform(REPEAT, &mut counts)?.contains("gb_loop_repeat(ctx,16)"));
    assert_eq!(counts, [("fixed", 1)].into());
    for bad in [
        REPEAT.replace("goto", "ctx->wram[0]=1; goto"),
        REPEAT.replace("01:4561", "02:4561"),
        REPEAT.replace("0x4560", "0x4562"),
    ] {
        assert_eq!(loops::transform(&bad, &mut Default::default())?, bad);
    }
    Ok(())
}

fn compile(root: &Path, opts: &[&str]) -> Result<()> {
    let cc = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    assert!(
        Command::new(cc)
            .current_dir(root)
            .args(["-O2", "-Iruntime/include", "cart_funcs_0.c", "-o", "test"])
            .args(opts)
            .status()?
            .success()
    );
    assert!(Command::new(root.join("test")).status()?.success());
    Ok(())
}
#[test]
fn scheduler_and_stops() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let inc = root.join("runtime/include");
    fs::create_dir_all(&inc)?;
    fs::write(inc.join("gbrt.h"), HEADER)?;
    let unit = root.join("cart_funcs_0.c");
    fs::write(
        &unit,
        format!("#include \"gbrt.h\"\nint passed;\nvoid f(GBContext *ctx){{\n{END}{PAIRS}"),
    )?;
    stops::run(root)?;
    assert!(fs::read_to_string(&unit)?.contains("gb_stop_or_step(ctx)"));
    compile(root, &[])?;
    compile(root, &["-DGBRT_ENABLE_PERFORMANCE_COUNTERS"])?;
    fs::write(inc.join("gbrt.h"), SCHEDULER)?;
    fs::write(
        root.join("cart_internal.h"),
        "#include \"runtime/include/gbrt.h\"\n",
    )?;
    fs::write(unit, BUS)?;
    windows::run(root, false)?;
    compile(root, &[])
}
