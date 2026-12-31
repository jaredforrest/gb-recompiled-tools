//! Compare the emitted fast guards with the controller rules for every
//! register setting and both CPU windows, including aliasing of bank 64.
struct GBContext {
    mbc_type: u8,
    rom_bank_low: u8,
    rom_size: usize,
}
unsafe fn gb_resolve_rom_bank(ctx: *const GBContext, addr: u16) -> u16 {
    let c = &*ctx;
    if addr >= 0x8000 {
        return 0;
    }
    if addr < 0x4000 {
        return if matches!(c.mbc_type, 1..=3) { 32 } else { 0 };
    }
    if matches!(c.mbc_type, 15..=19) {
        let raw = c.rom_bank_low % 128;
        return (usize::from(if raw == 0 { 1 } else { raw }) % (c.rom_size / 16384)) as u16;
    }
    0x1ff
}
include!("../src/mapper.rs.in");
#[test]
fn bank_guards() {
    for mbc_type in 0..=255 {
        for rom_bank_low in 0..=255 {
            for rom_size in [32768, 1024 * 1024, 2 * 1024 * 1024] {
                let c = GBContext {
                    mbc_type,
                    rom_bank_low,
                    rom_size,
                };
                for pc in [0, 0x3fff, 0x4000, 0x7fff, 0x8000, 0xffff] {
                    // SAFETY: Both mappers only read the initialized bank fields of this live stack context.
                    unsafe { assert_eq!(mapped_bank(&c, pc), gb_resolve_rom_bank(&c, pc)) }
                }
            }
        }
    }
}
