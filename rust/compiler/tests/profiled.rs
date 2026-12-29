//! Run the generated page in the actual runtime with a synthetic ROM.
//! At safe_ticks == cost the group must use individual timed operations.
use gb_static::{pages, Site};
use std::{env, fs, path::Path, process::Command};

#[test]
fn fused_and_scalar_paths_agree() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dir = env::temp_dir().join(format!("gb-pages-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let body = generate_profile();
    fixture::copy_guest(&root.join("src/guest"), &dir);
    let mut module = fs::read_to_string(dir.join("gbrt.rs")).unwrap();
    module.push_str("\n#[path=\"cartridge.rs\"] mod cartridge;\n");
    module.push_str(include_str!("data/profile_cases.rs"));
    module.push_str(include_str!("data/scanline_cases.rs"));
    fs::write(dir.join("gbrt.rs"), module).unwrap();
    fs::write(
        dir.join("cartridge.rs"),
        include_str!("../src/cartridge.rs.in")
            .replace("ROM_BYTES", "1048576")
            .replace("unsafe fn poll_bytes(", "pub(super) unsafe fn poll_bytes(")
            + &body,
    )
    .unwrap();
    let fixture = fs::read_to_string(dir.join("mod.rs")).unwrap()
        + r#"
#[no_mangle] static mut g_joypad_buttons:u8=255;
#[no_mangle] static mut g_joypad_dpad:u8=255;
#[no_mangle] extern "C" fn game_audio_submit(_:*const i16,_:usize){}
#[no_mangle] extern "C" fn gbrt_port_detach(_:*mut u8){}
fn main(){unsafe{gbrt::check()}}
"#;
    fs::write(dir.join("fixture.rs"), fixture).unwrap();
    let status = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .current_dir(&dir)
        .args(["--edition=2021", "fixture.rs"])
        .status()
        .unwrap();
    let ok = status.success()
        && Command::new(dir.join("fixture"))
            .status()
            .unwrap()
            .success();
    fs::remove_dir_all(dir).unwrap();
    assert!(ok);
}

#[path = "../src/fixture.rs"]
mod fixture;
fn generate_profile() -> String {
    let mut rom = vec![0; 1 << 20];
    // LD A,3 / LDH ($90),A / PUSH BC / POP DE / JR NZ,+2 / LD A,5
    rom[..11].copy_from_slice(&[0x3e, 3, 0xe0, 0x90, 0xc5, 0xd1, 0x20, 2, 0x3e, 5, 0]);
    // Banked code must stop immediately after remapping its own window.
    rom[16384..16391].copy_from_slice(&[0x3e, 2, 0xea, 0, 0x20, 0x3e, 9]);
    // Paired fixed-bank calls. The indirect form restores the saved
    // bank via BC and must preserve flags set by the callee.
    rom[100..120].copy_from_slice(&[
        0xf0, 0x83, 0xf5, 0x3e, 0x43, 0xe0, 0x83, 0xea, 0, 0x20, 0xcd, 0, 0x42, 0xf1, 0xe0, 0x83,
        0xea, 0, 0x20, 0xc9,
    ]);
    rom[130..152].copy_from_slice(&[
        0xf0, 0x83, 0xf5, 0x78, 0xe0, 0x83, 0xea, 0, 0x20, 1, 144, 0, 0xc5, 0xe9, 0xc1, 0x78, 0xe0,
        0x83, 0xea, 0, 0x20, 0xc9,
    ]);
    // A backward edge straddles the 512-byte page boundary.
    rom[510..514].copy_from_slice(&[0x05, 0x00, 0x20, 0xfc]);
    rom[600..603].copy_from_slice(&[0xc4, 0x6c, 0x02]);
    rom[620..623].copy_from_slice(&[0x3e, 7, 0xc9]);
    rom[700..712].copy_from_slice(&[
        0x21, 0xfc, 0xdf, 0xaf, 0xb6, 0x23, 0xb6, 0x23, 0x23, 0xb6, 0x20, 0xf4,
    ]);
    // A palette or fine-scroll write and both LCD status reads.
    rom[800..808].copy_from_slice(&[0xe0, 0x47, 0xe0, 0x43, 0xf0, 0x41, 0xf0, 0x44]);
    let graph = [
        800, 802, 804, 806, 510, 511, 512, 600, 620, 622, 700, 100, 113, 130, 144, 0, 2, 4, 5, 6,
        8, 0x4000, 0x4002, 0x4005,
    ]
    .into_iter()
    .map(|pc| {
        let s = Site { bank: pc >> 14, pc };
        (s, s.decode(&rom).unwrap())
    })
    .collect();
    let (body, n) = pages::generate(&rom, &graph);
    assert_eq!(n, 24);
    body
}
