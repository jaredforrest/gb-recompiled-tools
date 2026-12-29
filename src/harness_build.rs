use super::*;
fn bindings(root: &Path, fusion: bool) -> Result<()> {
    let mut cmd = Command::new("bindgen");
    let functions = concat!(
        "cart_(init|default_config)|gb_(debug_step|context_create|context_destroy|tick|",
        "audio_state_size)|gbrt_audio_sync"
    );
    cmd.current_dir(root)
        .arg(if fusion {
            "groups.h"
        } else {
            "generated/cart.h"
        })
        .args(["--allowlist-type", "GB(Context|Config|PPU|ExecutionMode)"])
        .args(["--allowlist-function", functions]);
    if fusion {
        cmd.args(["--allowlist-var", "groups"]);
    }
    cmd.args(["--no-doc-comments", "--rust-target", "1.85"])
        .args([
            "--rust-edition",
            "2024",
            "--formatter",
            "none",
            "--output",
            "bindings.rs",
        ])
        .args([
            "--",
            "-std=gnu11",
            "-DGBTOOLS_RUST_HARNESS",
            "-Igenerated",
            "-Igenerated/runtime/include",
        ])
        .args(["-include", "ppu.h", "-include", "audio.h"]);
    run(&mut cmd)
}
pub(super) fn compile(cc: &Path, root: &Path, name: &str, fusion: bool) -> Result<PathBuf> {
    let out = root.join("generated");
    let exe = root.join(name);
    let mut command = Command::new(cc);
    command
        .current_dir(root)
        .args([
            "-std=gnu11",
            "-O2",
            "-ffunction-sections",
            "-fdata-sections",
            "-Igenerated",
            "-Igenerated/runtime/include",
            "-I.",
        ])
        .arg("-r")
        .args(["generated/cart.c", "generated/cart_rom.c"])
        .args(files(&out, "cart_funcs_")?)
        .args(files(&out, "cart_dispatch_chunk_")?);
    for src in [
        "gbrt",
        "interpreter",
        "ppu",
        "audio",
        "audio_stats",
        "gbrt_data_mod",
        "gbrt_hash",
    ] {
        command.arg(format!("generated/runtime/src/{src}.c"));
    }
    if fusion {
        command.args(["-DGBTOOLS_RUST_HARNESS", "-x", "c", "groups.h"]);
    }
    let object = root.join("runtime.o");
    run(command.arg("-o").arg(&object))?;
    bindings(root, fusion)?;
    let mut rustc = Command::new("rustc");
    rustc
        .current_dir(root)
        .env("GBTOOLS_BINDINGS", root.join("bindings.rs"))
        .args(["--edition", "2024", "-O", "-Dwarnings", "-C"])
        .arg(format!("linker={}", cc.display()))
        .args(["-C", "link-arg=runtime.o", "-C", "link-arg=-lm"]);
    if fusion {
        rustc.args(["--cfg", "fusion"]);
    }
    run(rustc
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("harness/main.rs"))
        .arg("-o")
        .arg(&exe))?;
    Ok(exe)
}
