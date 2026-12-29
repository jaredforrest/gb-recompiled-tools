use super::*;
const FIELDS: &str = r"    union {
        struct { uint8_t stopped, single_step_mode; };
        uint16_t stop_or_step;
    };
$1";
const CHECK: &str = r"static inline bool gb_stop_or_step(GBContext *ctx) {
#ifdef GBRT_ENABLE_PERFORMANCE_COUNTERS
    return gbrt_generated_safepoint(ctx) || ctx->single_step_mode;
#else
    return ctx->stop_or_step != 0;
#endif
}

";
pub fn run(root: &Path) -> Result<()> {
    let path = root.join("runtime/include/gbrt.h");
    let source = fs::read_to_string(&path)?;
    let fields = re!(
        r"    uint8_t stopped;[^\n]*\n(    uint8_t stop_mode_active;[^\n]*\n    uint8_t halt_bug;[^\n]*\n)    uint8_t single_step_mode;[^\n]*\n"
    );
    ensure!(
        fields.find_iter(&source).count() == 1,
        "expected original runtime control fields"
    );
    let mut code = fields.replace(&source, FIELDS).into_owned();
    let marker = "static inline void gbrt_note_generated_direct_transition(";
    let pos = code
        .find(marker)
        .ok_or_else(|| anyhow::anyhow!("missing transition function"))?;
    code.insert_str(pos, CHECK);
    let mut count = 0;
    rewrite(root, |src| {
        count += src.matches(END).count();
        Ok(src.replace(END, "    if (gb_stop_or_step(ctx)) return;\n"))
    })?;
    fs::write(path, code)?;
    println!("Paired returns {count}");
    Ok(())
}
