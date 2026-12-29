//! Instrument a private copy of a generated cartridge for the simulator only.
use std::{env, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::args_os().nth(1).expect("temporary directory"));
    let cart = root.join("game/src/guest/cartridge.rs");
    let platform = root.join("firmware/sim/platform.rs");
    let source = fs::read_to_string(&cart).unwrap();
    let pattern = "let cell=(*ctx).wram.add(";
    let mut parts = source.split(pattern);
    let mut code = parts.next().unwrap().to_owned();
    let mut count = 0;
    for part in parts {
        code.push_str(&format!("FUSIONS[{count}]+=1;{pattern}"));
        code.push_str(part);
        count += 1;
    }
    assert!(count > 0, "no guarded WRAM sequences");
    code.push_str(&format!(
        "\npub(crate) static mut FUSIONS:[u32;{count}]=[0;{count}];\n"
    ));
    let sim = fs::read_to_string(&platform).unwrap();
    let marker = "vTaskDelay(1);";
    assert_eq!(sim.matches(marker).count(), 1);
    let hook = format!(
        r#"{marker}
        if j+1==ROUTE.len(){{ for k in 0..{count} {{printf(b"H %u %u\n\0".as_ptr().cast(),k as u32,super::cartridge::FUSIONS[k]);}} }}"#
    );
    fs::write(cart, code).unwrap();
    fs::write(platform, sim.replace(marker, &hook)).unwrap();
    println!("{count}");
}
