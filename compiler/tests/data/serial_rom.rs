// Optional, local 32 KiB serial test ROM. These cartridges use the fallback
// interpreter, since native dispatch requires a 64-bank MBC3 cartridge.
pub unsafe fn run_serial_rom(path: std::ffi::OsString) {
    use std::cell::RefCell;
    thread_local! { static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) }; }
    unsafe extern "C" fn receive(_: *mut GBContext, byte: u8) {
        OUTPUT.with_borrow_mut(|bytes| bytes.push(byte));
    }
    let rom = std::fs::read(path).unwrap();
    assert_eq!(rom.len(), 32768);
    assert_eq!(cartridge::rom_size, rom.len());
    cartridge::rom_data = rom.as_ptr();
    let ctx = gb_context_create(cartridge::cart_default_config());
    assert!(!ctx.is_null());
    cartridge::cart_init(ctx);
    (*ctx).callbacks.on_serial_byte = Some(receive);
    let mut strips: [[crate::ppu::Strip; 12]; 12] = core::mem::zeroed();
    for (i, block) in strips.iter_mut().enumerate() {
        crate::ppu::strip_mem[i] = block.as_mut_ptr().cast();
    }
    crate::ppu::track_video(ctx.cast());
    for _ in 0..1800 {
        play_slice(ctx, 0);
        if OUTPUT.with_borrow(|bytes| bytes.ends_with(b"Passed\n") || bytes.ends_with(b"Failed\n"))
        {
            break;
        }
    }
    gb_context_destroy(ctx);
    crate::ppu::strip_mem = [core::ptr::null_mut(); 12];
    cartridge::rom_data = core::ptr::null();
    OUTPUT.with_borrow(|bytes| {
        println!("{}", String::from_utf8_lossy(bytes));
        assert!(bytes.ends_with(b"Passed\n"), "no passing serial result");
    });
}
