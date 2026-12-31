//! Build a private simulator fixture. All instruction bytes are synthetic.
use gb_static::pages::functions::{generate_with_mode, Mode};
use std::{env, fmt::Write, fs, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(env::args_os().nth(1).ok_or("missing output directory")?);
    let mut rom = vec![0u8; 1 << 20];
    let mut map = String::new();
    for op in 0x80..=0xbfu8 {
        if op & 7 == 6 {
            continue;
        }
        let pc = 0x2000 + usize::from(op) * 2;
        rom[pc..pc + 2].copy_from_slice(&[op, 0xc9]);
        writeln!(map, "fn 00:{pc:04x} {pc:04x} {:04x}", pc + 1)?;
    }
    let (code, count, asm) = generate_with_mode(&rom, &map, "", Mode::Leaf)?;
    assert_eq!(count, 112);
    assert_eq!(asm.matches(".global body_").count(), 56);
    fs::write(out.join("src/guest/cartridge.rs"), code)?;
    fs::write(out.join("xtensa/cart_funcs_native.S"), asm)?;
    Ok(())
}
