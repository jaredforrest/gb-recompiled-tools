//! Run the real guest modules against an asset-free cartridge and private memory.
use std::{env, fs, path::Path, process::Command};

#[test]
fn bus_and_synchronization() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dir = env::temp_dir().join(format!("gb-bus-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fixture::copy_guest(&root.join("src/guest"), &dir).expect("copy runtime fixture");
    let (cart, _, _) =
        gb_static::pages::functions::generate(&vec![0; 32768], "fn 00:0000 0000", "").unwrap();
    fs::write(dir.join("cartridge.rs"), cart).unwrap();
    let runtime = fs::read_to_string(dir.join("gbrt.rs")).unwrap();
    fs::write(
        dir.join("gbrt.rs"),
        runtime
            + "\n#[path=\"cartridge.rs\"] mod cartridge;\n"
            + include_str!("data/bus_cases.rs")
            + include_str!("data/controller_cases.rs")
            + include_str!("data/ppu_cases.rs")
            + include_str!("data/interpreter_cases.rs")
            + include_str!("data/runtime_cases.rs")
            + include_str!("data/loop_cases.rs")
            + include_str!("data/row_cases.rs")
            + include_str!("data/ly_cases.rs")
            + include_str!("data/bank_cases.rs")
            + include_str!("data/persistence_cases.rs")
            + include_str!("data/opcode_cases.rs")
            + include_str!("data/snapshots.rs")
            + include_str!("data/serial_rom.rs"),
    )
    .unwrap();
    let fixture = fs::read_to_string(dir.join("mod.rs")).unwrap() + FIXTURE;
    fs::write(dir.join("fixture.rs"), fixture).unwrap();
    let built = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .current_dir(&dir)
        .args(["--edition=2021", "-Awarnings", "fixture.rs"])
        .status()
        .unwrap();
    let passed = built.success()
        && Command::new(dir.join("fixture"))
            .current_dir(&dir)
            .status()
            .unwrap()
            .success();
    if passed {
        if let Some(paths) = env::var_os("GB_SERIAL_ROMS") {
            for path in env::split_paths(&paths) {
                let result = Command::new(dir.join("fixture"))
                    .arg(&path)
                    .status()
                    .unwrap();
                assert!(
                    result.success(),
                    "serial test failed for {}",
                    path.display()
                );
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
    assert!(passed);
}

#[path = "../src/fixture.rs"]
mod fixture;

const FIXTURE: &str = r#"
#[no_mangle] static mut g_joypad_buttons:u8=255;
#[no_mangle] static mut g_joypad_dpad:u8=255;
#[no_mangle] extern "C" fn game_audio_submit(_:*const i16,_:usize){}
#[no_mangle] extern "C" fn gbrt_port_detach(_:*mut u8){}
fn main() {
    unsafe {
        if let Some(path) = std::env::args_os().nth(1) {
            return gbrt::run_serial_rom(path);
        }
        gbrt::check_bus();
        gbrt::check_interrupts();
        gbrt::check_dma();
        gbrt::check_banks();
        gbrt::check_bus_contention();
        gbrt::check_ppu();
        gbrt::check_interpreter();
        gbrt::check_runtime();
        gbrt::check_snapshots();
        gbrt::check_loops();
    }
}
"#;
