use super::{Path, PathBuf, Result, ensure, fixture, fs};
use std::{io::Write, process::Command};

#[derive(clap::Args)]
pub struct Options {
    #[arg(requires_all=["trace","budget"])]
    cartridge: Option<PathBuf>,
    trace: Option<PathBuf>,
    budget: Option<usize>,
}

fn checked(cmd: &mut Command) -> Result<()> {
    ensure!(cmd.status()?.success(), "command failed {cmd:?}");
    Ok(())
}

fn synthetic(bin: &Path, root: &Path) -> Result<()> {
    fixture::write(&root.join("input"))?;
    fs::copy(root.join("input/cart.gb"), root.join("cart.gb"))?;
    let map = fs::read(root.join("input/trace.map"))?;
    fs::write(root.join("bad"), &map[..map.len() - 1])?;
    let rejection = Command::new(bin.join("gbscan"))
        .current_dir(root)
        .args(["cart.gb", "badout", "bad", "1"])
        .output()?;
    ensure!(
        !rejection.status.success()
            && String::from_utf8_lossy(&rejection.stderr)
                .contains("Expected one 0, 1 or 3 per physical ROM byte"),
        "invalid trace rejection failed"
    );
    for budget in ["0", "3", "100"] {
        checked(Command::new(bin.join("gbscan")).current_dir(root).args([
            "cart.gb",
            budget,
            "input/trace.map",
            budget,
        ]))?;
    }
    fs::create_dir(root.join("expanded"))?;
    for name in ["pcs", "entries.txt", "arms.csv"] {
        fs::copy(
            root.join("100").join(name),
            root.join("expanded").join(name),
        )?;
    }
    Ok(())
}

// Compile inside the private scratch crate so tests see the exact guest layout
// without exposing internals in the production runtime.
fn compile(root: &Path) -> Result<()> {
    let guest = root.join("generated/src/guest");
    let mut host = fs::File::create_new(guest.join("test.rs"))?;
    host.write_all(&fs::read(guest.join("mod.rs"))?)?;
    writeln!(host, "\n{}", include_str!("../native/host.rs"))?;
    for (name, source) in [
        ("arms.rs", include_str!("../native/arms.rs")),
        ("cases.rs", include_str!("../native/cases.rs")),
        ("chains.rs", include_str!("../native/chains.rs")),
        ("compare.rs", include_str!("../native/compare.rs")),
    ] {
        fs::write(guest.join(name), source)?;
    }
    let mut runtime = fs::OpenOptions::new()
        .append(true)
        .open(guest.join("gbrt.rs"))?;
    writeln!(runtime, "\n#[path=\"cases.rs\"] pub mod cases;")?;
    checked(Command::new("rustc").current_dir(root).args([
        "--edition",
        "2021",
        "--cfg",
        r#"feature="scalar-dispatch""#,
        "-O",
        "generated/src/guest/test.rs",
        "-o",
        "native-test",
    ]))
}

pub fn verify(args: Options) -> Result<()> {
    let bin = std::env::current_exe()?;
    let bin = bin
        .parent()
        .ok_or_else(|| anyhow::anyhow!("missing executable directory"))?;
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let mode = if let (Some(cart), Some(trace), Some(budget)) =
        (args.cartridge, args.trace, args.budget)
    {
        fs::copy(cart, root.join("cart.gb"))?;
        fs::copy(trace, root.join("trace.map"))?;
        checked(
            Command::new(bin.join("gbscan"))
                .current_dir(&root)
                .args(["cart.gb", "expanded", "trace.map"])
                .arg(budget.to_string()),
        )?;
        "custom"
    } else {
        synthetic(bin, &root)?;
        "fixture"
    };
    checked(
        Command::new(bin.join("gbselect"))
            .current_dir(&root)
            .env("S3_PC_MAP", root.join("expanded/pcs"))
            .args([
                "--reachable-only",
                "--use-trace",
                "expanded/entries.txt",
                "--limit",
                "0",
                "cart.gb",
                "-o",
                "generated",
            ]),
    )?;
    compile(&root)?;
    checked(
        Command::new(root.join("native-test"))
            .current_dir(&root)
            .arg(mode),
    )
}
