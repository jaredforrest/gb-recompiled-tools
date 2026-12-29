//! Frozen outputs of the pinned analyzer and both original execution paths.
//! No external checkout, proprietary ROM or generated machine code required.
use sha2::{Digest, Sha256};
use std::{fs, process::Command};

#[test]
fn reference_reports_and_selection() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    assert!(
        Command::new(env!("CARGO_BIN_EXE_gbtools"))
            .current_dir(dir)
            .args(["fixture", "."])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new(env!("CARGO_BIN_EXE_gbscan"))
            .current_dir(dir)
            .env("S3_PC_MAP", "missing")
            .args(["cart.gb", "report"])
            .status()
            .unwrap()
            .success()
    );
    assert!(!dir.join("report/pcs").exists());
    assert!(!dir.join("report/entries.txt").exists());
    let rom = fs::read(dir.join("cart.gb")).unwrap();
    assert_eq!(gbtools::instruction_sites(&rom, false).unwrap().len(), 275);
    assert_eq!(gbtools::instruction_sites(&rom, true).unwrap().len(), 304);
    for (file, digest) in [
        (
            "arms.csv",
            "c2dab1c455314086acfdd4e4d43b45bb46c25c562e25a76e1faa5d3aaaf4b0d5",
        ),
        (
            "banks.csv",
            "9cbe49c2494b8c0f1bbbd7685b79dfe05f05d36e1204e10c4c157f14e23bfbe0",
        ),
        (
            "candidates.map",
            "7b25dd465b2bce07c10711c6d2248c24e8c1700295e5f0d2a49e5855a6032c53",
        ),
        (
            "diagnostics.csv",
            "e92ab38bf03d24be18b2a1d0e5a5fb9558288ca250ea4d49205f5a006fa27d11",
        ),
        (
            "sites.csv",
            "ec1bd090f2e99677c4a3ce0907f21c1d968918985e00324e1aaae184b55eaf7a",
        ),
    ] {
        let bytes = fs::read(dir.join("report").join(file)).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(bytes)), digest, "{file}");
    }
}

#[test]
fn generated_steps_match_original_and_fused_cartridges() {
    let run = Command::new(env!("CARGO_BIN_EXE_gbtools"))
        .arg("differential")
        .env("GB_TRACE_STATES", "1")
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let mut digest = Sha256::new();
    let mut count = 0;
    for line in run
        .stdout
        .split_inclusive(|b| *b == b'\n')
        .filter(|l| l.starts_with(b"STATE "))
    {
        digest.update(line);
        count += 1;
    }
    assert_eq!(count, 40931);
    assert_eq!(
        format!("{:x}", digest.finalize()),
        "9d06998807ca7fb08fc810561623c86b6f4fb478288b224f8dfcf846f22b26a9"
    );
}

// Test the crate exactly as delivered. The execution harness adds test-only
// modules and cannot catch a missing Cargo file or an accidental native build.
#[test]
fn generated_library_builds_offline_without_c_or_cpp() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let run = |program: &str, args: &[&str]| {
        let output = Command::new(program)
            .current_dir(dir)
            .args(args)
            .env_remove("S3_PC_MAP")
            .env("CARGO_TARGET_DIR", dir.join("target"))
            .env("CC", dir.join("no-cc"))
            .env("CXX", dir.join("no-cxx"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{program}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run(env!("CARGO_BIN_EXE_gbtools"), &["fixture", "."]);
    run(
        env!("CARGO_BIN_EXE_gbselect"),
        &["cart.gb", "-o", "generated"],
    );
    let digest = Sha256::digest(fs::read(dir.join("cart.gb")).unwrap());
    assert_eq!(
        fs::read_to_string(dir.join("generated/rom.sha256"))
            .unwrap()
            .trim(),
        format!("{digest:x}")
    );
    run(
        env!("CARGO"),
        &[
            "build",
            "--frozen",
            "--manifest-path",
            "generated/Cargo.toml",
        ],
    );
}
