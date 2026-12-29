use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};

fn copy_sources(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir(dst)?;
    for item in fs::read_dir(src)? {
        let item = item?;
        let target = dst.join(item.file_name());
        let kind = item.file_type()?;
        if kind.is_dir() {
            copy_sources(&item.path(), &target)?;
        } else if kind.is_file() && item.path().extension().is_some_and(|ext| ext == "rs") {
            fs::copy(item.path(), &target)?;
        }
    }
    Ok(())
}

fn append(file: &Path, text: &str) -> Result<()> {
    let mut out = fs::OpenOptions::new().append(true).open(file)?;
    writeln!(out, "\n{text}")?;
    Ok(())
}

pub(super) fn write(runtime: &Path, output: &Path, rom: &[u8], body: &str) -> Result<()> {
    let src = runtime
        .join("src")
        .canonicalize()
        .context("Missing runtime source. Set --runtime-dir")?;
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    ensure!(
        !parent.canonicalize()?.starts_with(&src),
        "Output cannot be inside runtime sources"
    );
    fs::create_dir(output).context("Use a fresh output directory")?;
    for name in ["Cargo.toml", "Cargo.lock", "LICENSE"] {
        fs::copy(runtime.join(name), output.join(name))?;
    }
    append(
        &output.join("Cargo.toml"),
        "[features]\ndefault = [\"scalar-dispatch\"]\nscalar-dispatch = []",
    )?;
    copy_sources(&src, &output.join("src"))?;
    let guest = output.join("src/guest");
    append(
        &guest.join("gbrt.rs"),
        "#[path=\"cartridge.rs\"] mod cartridge;",
    )?;
    write_cartridge(output, &guest, rom, body)
}

fn write_cartridge(output: &Path, guest: &Path, rom: &[u8], body: &str) -> Result<()> {
    let digest = Sha256::digest(rom);
    fs::write(output.join("rom.sha256"), format!("{digest:x}\n"))?;
    let template = include_str!("../../rust/compiler/src/cartridge.rs.in")
        .replace("ROM_BYTES", &rom.len().to_string());
    let mut file = fs::File::create_new(guest.join("cartridge.rs"))?;
    writeln!(file, "{template}{body}")?;
    writeln!(file, "const ROM_DIGEST: [u8; 32] = {digest:?};")?;
    Ok(())
}
