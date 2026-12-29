use super::*;
use std::process::Command;
#[derive(clap::Args)]
pub struct Options {
    scan: PathBuf,
    select: PathBuf,
    cc: PathBuf,
    #[arg(requires_all=["trace","budget"])]
    cartridge: Option<PathBuf>,
    trace: Option<PathBuf>,
    budget: Option<usize>,
}
fn run(cmd: &mut Command) -> Result<()> {
    ensure!(cmd.status()?.success(), "command failed {cmd:?}");
    Ok(())
}
fn copy(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir(dst)?;
    for item in fs::read_dir(src)? {
        let item = item?;
        let path = dst.join(item.file_name());
        if item.file_type()?.is_dir() {
            copy(&item.path(), &path)?;
        } else {
            fs::copy(item.path(), path)?;
        }
    }
    Ok(())
}
fn check_profiles(out: &Path, root: &Path, cc: &Path) -> Result<()> {
    let original = root.join("original");
    copy(out, &original)?;
    compact::run(out, false)?;
    dispatch::run(&original, out, cc)?;
    for mode in ["--profile-eligible", "--profile"] {
        let profile = root.join(mode);
        copy(&original, &profile)?;
        run(Command::new(std::env::current_exe()?)
            .arg("fuse")
            .arg(&profile)
            .arg(mode))?;
        for file in files(&profile, "cart_funcs_")? {
            run(Command::new(cc)
                .current_dir(&profile)
                .args(["-std=gnu11", "-fsyntax-only", "-I.", "-Iruntime/include"])
                .arg(file))?;
        }
    }
    Ok(())
}
fn compile(cc: &Path, root: &Path, name: &str, harness: &str) -> Result<PathBuf> {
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
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(harness))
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
    run(command.args(["-Wl,--gc-sections", "-lm", "-o"]).arg(&exe))?;
    Ok(exe)
}
pub fn verify(args: Options) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let out = root.join("generated");
    let synthetic = args.cartridge.is_none();
    let folder = if let (Some(cart), Some(trace), Some(budget)) =
        (args.cartridge, args.trace, args.budget)
    {
        fs::copy(cart, root.join("cart.gb"))?;
        run(Command::new(args.scan)
            .current_dir(root)
            .args(["cart.gb", "analysis"])
            .arg(trace.canonicalize()?)
            .arg(budget.to_string()))?;
        root.join("analysis")
    } else {
        fixture::scan(&args.scan, root)?;
        root.join("100")
    };
    run(Command::new(args.select)
        .current_dir(root)
        .env("S3_PC_MAP", folder.join("pcs"))
        .args(["--reachable-only", "--use-trace"])
        .arg(folder.join("entries.txt"))
        .args(["--limit", "0", "cart.gb", "-o", "generated"]))?;
    if synthetic {
        check_profiles(&out, root, &args.cc)?;
    }
    let arms = folder.join("arms.csv");
    let compare = compile(&args.cc, root, "compare", "test.c")?;
    run(Command::new(&compare).current_dir(root).arg(&arms))?;
    if !synthetic {
        return Ok(());
    }
    run(Command::new(compare)
        .current_dir(root)
        .arg(&arms)
        .arg("branches"))?;
    verify_fused(root, &out, &args.cc, &arms)
}
fn verify_fused(root: &Path, out: &Path, cc: &Path, arms: &Path) -> Result<()> {
    run(Command::new(std::env::current_exe()?)
        .current_dir(root)
        .args(["fuse", "generated", "--test-header", "groups.h"]))?;
    let fusion = compile(cc, root, "check_fusion", "fusion_test.c")?;
    run(Command::new(fusion).current_dir(root))?;
    // Close every scheduler window and verify the complete transformed output.
    stops::run(out)?;
    let control = out.join("runtime/include/gbrt.h");
    fs::write(
        &control,
        fs::read_to_string(&control)?.replacen(
            "typedef struct GBContext {",
            "typedef struct GBContext {\n    uint32_t safe_ticks;",
            1,
        ),
    )?;
    windows::run(out, true)?;
    let closed = compile(cc, root, "closed", "test.c")?;
    run(Command::new(&closed).current_dir(root).arg(arms))?;
    run(Command::new(closed)
        .current_dir(root)
        .arg(arms)
        .arg("branches"))
}
