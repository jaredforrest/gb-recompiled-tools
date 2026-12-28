//! Compile every lowering with the actual runtime types, including opcodes
//! absent from the replay. The fixture contains no cartridge assets.
use gb_static::{emit, Site};
use std::{env, fs, path::Path, process::Command};
#[test]
fn all_lowerings_typecheck() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dir = env::temp_dir().join(format!("gb-static-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut bytes = vec![0; 32768];
    let mut sites = Vec::new();
    for n in 0..512u16 {
        let pc = n * 3;
        let offset = usize::from(pc);
        bytes[offset..offset + 3].copy_from_slice(&if n < 256 {
            [n as u8, 0xff, 0xff]
        } else {
            [0xcb, n as u8, 0]
        });
        sites.push(Site { bank: 0, pc }.decode(&bytes).unwrap());
    }
    let graph = sites.iter().map(|i| (i.site, *i)).collect();
    let (pages, selected) = gb_static::pages::generate(&bytes, &graph);
    assert_eq!(selected, 499);
    let (body, count) = emit(sites);
    assert_eq!(count, 496);
    for body in [body, pages] {
        let cartridge =
            include_str!("../src/cartridge.rs.in").replace("ROM_BYTES", "32768") + &body;
        fs::write(dir.join("cartridge.rs"), cartridge).unwrap();
        let guest = root.join("src/guest");
        let source = fs::read_to_string(guest.join("gbrt.rs")).unwrap();
        for entry in fs::read_dir(guest).unwrap() {
            let file = entry.unwrap();
            if file.path().extension().is_some_and(|ext| ext == "rs") {
                fs::copy(file.path(), dir.join(file.file_name())).unwrap();
            }
        }
        fs::write(
            dir.join("guest.rs"),
            "mod state; mod audio; mod ppu; mod gbrt;",
        )
        .unwrap();
        fs::write(
            dir.join("gbrt.rs"),
            source + "\n#[path=\"cartridge.rs\"] mod cartridge;\n",
        )
        .unwrap();
        let status = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .current_dir(&dir)
            .args([
                "--edition=2021",
                "--crate-type=lib",
                "--emit=metadata",
                "-Awarnings",
                "guest.rs",
            ])
            .status()
            .unwrap();
        assert!(status.success());
    }
    fs::remove_dir_all(dir).unwrap();
}
