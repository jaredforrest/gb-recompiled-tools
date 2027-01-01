//! Prepare a private copy of a trained cartridge and build a board image.
//! This command has no device access.
use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::process::Command;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(clap::ValueEnum, Clone, Copy)]
enum Variant {
    Stream,
    Blank,
    Idle,
    Commands,
    Span,
    Combined,
    Guarded,
    WorkerClip,
    EventControl,
    Events,
    LongEvents,
    Deadline,
    Balanced,
}

#[derive(clap::Args)]
pub struct Options {
    rom: PathBuf,
    irq_crate: PathBuf,
    rows: PathBuf,
    slices: PathBuf,
    new_dir: PathBuf,
    variant: Variant,
}

fn validate(rows: &str, slices: &str) -> Result<()> {
    let mut count = 0usize;
    for line in rows.lines().filter(|s| !s.trim().is_empty()) {
        let row = line.trim().strip_prefix('{').context("expected row")?;
        let (n, _) = row.split_once(',').context("expected count")?;
        count = count.checked_add(n.parse()?).context("slice overflow")?;
    }
    let mut previous = 0;
    for line in slices.lines() {
        let n = line.parse::<usize>()?;
        ensure!(previous < n && n <= count, "invalid slice {n}");
        previous = n;
    }
    ensure!(previous != 0, "no slices");
    Ok(())
}

fn copy_tree(src: &Path, dest: &Path) -> Result<()> {
    fs::create_dir(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dest.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            ensure!(kind.is_file(), "expected regular file");
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn prepare(root: &Path, cart: &Path, game: &Path, variant: Variant) -> Result<()> {
    fs::create_dir(game)?;
    for name in ["Cargo.toml", "Cargo.lock", "rom.sha256"] {
        fs::copy(cart.join(name), game.join(name))?;
    }
    copy_tree(&cart.join("src"), &game.join("src"))?;
    fs::copy(root.join("src/replay.rs"), game.join("src/replay.rs"))?;
    if cart.join("xtensa").exists() {
        copy_tree(&cart.join("xtensa"), &game.join("xtensa"))?;
    }
    // Keep the generated cartridge module attached to the current slice driver.
    let driver = fs::read_to_string(root.join("src/guest/gbrt.rs"))?;
    fs::write(
        game.join("src/guest/gbrt.rs"),
        format!("{driver}\n#[path=\"cartridge.rs\"] mod cartridge;\n"),
    )?;
    let modules = "mod commit_at bus bus_lcd audio_stream ppu_oam ppu_line_events ppu_tick ppu_halt_line
        raster raster_stream raster_draw raster_fetch raster_bounds raster_deadline raster_clips
        ppu_line ppu_clip ppu_tracking ppu_pixels tick scheduler
        scheduler/idle scheduler/span audio_registers bus_write_io tick/stable deadlines/audio";
    let extra = match variant {
        Variant::EventControl | Variant::Events | Variant::LongEvents => {
            "timed_bus cpu_timing/stack cpu_window constant_poll cpu_timing deadlines
             video_events ppu_stat reserved_devices
             legacy_loops counter_loop poll_loops cpu_timing/arithmetic_and_jumps oam_access oam_access_read"
        }
        _ => "",
    };
    for name in modules.split_whitespace().chain(extra.split_whitespace()) {
        let path = format!("src/guest/{name}.rs");
        fs::copy(root.join(&path), game.join(&path))?;
    }
    Ok(())
}

pub fn run(o: Options) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("rust");
    let digest = Sha256::digest(fs::read(&o.rom)?);
    let expected = fs::read_to_string(o.irq_crate.join("rom.sha256"))?;
    ensure!(
        format!("{digest:x}") == expected.trim(),
        "cartridge mismatch"
    );
    validate(
        &fs::read_to_string(&o.rows)?,
        &fs::read_to_string(&o.slices)?,
    )?;
    let mut dir = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut dir, 0o700);
    dir.create(&o.new_dir)?;
    let out = o.new_dir.canonicalize()?;
    let game = out.join("game");
    prepare(&root, &o.irq_crate, &game, o.variant)?;
    let board = out.join("board");
    let mut build = Command::new("nu");
    configure(&mut build, o.variant);
    build
        .env("REPLAY_ROWS", o.rows.canonicalize()?)
        .env("DUAL_SLICES", o.slices.canonicalize()?)
        .env("FLOOR_STAGE", "4")
        .env("GRAY_OVERLAP", "0")
        .env("PPU_WINDOW", "0")
        .env("PPU_WORKER", "0");
    build
        .arg(root.join("scripts/firmware.nu"))
        .arg(o.rom.canonicalize()?)
        .arg(game)
        .arg(&board)
        .arg("board");
    ensure!(build.status()?.success(), "firmware build failed");
    export_symbols(&board, &out)
}

fn export_symbols(board: &Path, out: &Path) -> Result<()> {
    let nm = Command::new("xtensa-esp32s3-elf-nm")
        .arg("-nSC")
        .arg(board.join("out/inkgb_rust.elf"))
        .output()?;
    ensure!(nm.status.success(), "symbol export failed");
    fs::write(out.join("board.nm"), nm.stdout)?;
    Ok(())
}

#[test]
fn slice_order_and_bounds() {
    let rows = "{5,0,0},\n{2,1,2},";
    assert!(validate(rows, "1\n4\n7").is_ok());
    for bad in ["", "0", "7\n6", "3\n3", "8"] {
        assert!(validate(rows, bad).is_err());
    }
}

fn configure(build: &mut Command, variant: Variant) {
    for key in "RASTER CLIP_JOBS PARALLEL_ROWS ROW_STREAM FUSED_LINES STREAM_CLOCK LINE_EVENTS
        LATCHED_STAT PC_SAMPLE PLAYOUT AUDIO_STREAM AUDIO_WORKER AUDIO_LATCH EARLY_AUDIO
        CART_PSRAM INTERNAL_HISTORY FAST_PACK HOT_IRAM SHARE_ROWS"
        .split_whitespace()
    {
        build.env(key, "1");
    }
    use Variant::{
        Balanced, Blank, Combined, Commands, Deadline, EventControl, Events, Guarded, LongEvents,
        Span, Stream, WorkerClip,
    };
    let events = matches!(variant, Events | LongEvents);
    let clips = events || matches!(variant, WorkerClip | EventControl | Balanced);
    let guarded = clips || matches!(variant, Guarded | Deadline);
    for (key, active) in [
        ("BLANK_BUS", matches!(variant, Blank)),
        ("IDLE_IRQ", !matches!(variant, Stream | Blank)),
        (
            "AV_COMMANDS",
            guarded || matches!(variant, Commands | Combined),
        ),
        ("EVENT_SPAN", guarded || matches!(variant, Span | Combined)),
        ("LOCAL_LEVEL", guarded),
        ("WORKER_CLIP", clips),
        ("VIDEO_EVENTS", events),
        ("LONG_EVENTS", matches!(variant, LongEvents)),
        ("DEADLINE_JOBS", matches!(variant, Deadline | Balanced)),
    ] {
        build.env(key, if active { "1" } else { "0" });
    }
}
