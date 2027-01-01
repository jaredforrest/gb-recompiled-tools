//! Check the threshold without depending on a particular cartridge.
use gb_static::pages::functions::{generate_with_mode, Mode};

#[test]
fn only_hot_resident_entries_inline_timing() {
    let rom = vec![0; 32768];
    for (mode, count) in [
        (Mode::Resident, 4095),
        (Mode::Resident, 4096),
        (Mode::Compact, 4096),
    ] {
        let profile = format!("{count} 00:0000");
        let (code, _, _) = generate_with_mode(&rom, "fn 00:0000 0000", &profile, mode).unwrap();
        let body = code.split_once("fn body_0000(").unwrap().1;
        let inline = cfg!(feature = "hot-registers") && mode == Mode::Resident && count >= 4096;
        assert_eq!(body.contains("cold_advance as advance"), !inline);
        assert!(body.contains("cold_load as load"));
        assert!(body.contains("cold_store as store"));
    }
}
