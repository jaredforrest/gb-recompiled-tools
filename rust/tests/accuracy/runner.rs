pub unsafe fn accuracy() {
    use std::cell::RefCell;
    thread_local! {static OUTPUT:RefCell<Vec<u8>>=const {RefCell::new(Vec::new())};}
    unsafe extern "C" fn receive(_: *mut GBContext, b: u8) {
        OUTPUT.with_borrow_mut(|x| x.push(b));
    }
    let file = std::env::args().nth(1).unwrap();
    let rom = std::fs::read(&file).unwrap();
    assert!(matches!(rom.len(), 32768 | 65536));
    let ctx = gb_context_create(cartridge::cart_default_config());
    assert!(!ctx.is_null());
    assert!(gb_context_load_rom(ctx, rom.as_ptr(), rom.len()));
    gb_context_reset(ctx, true);
    (*ctx).callbacks.on_serial_byte = Some(receive);
    let mut strips: [[crate::ppu::Strip; 12]; 12] = core::mem::zeroed();
    for (i, s) in strips.iter_mut().enumerate() {
        crate::ppu::strip_mem[i] = s.as_mut_ptr().cast();
    }
    crate::ppu::track_video(ctx.cast());
    let ram_protocol = std::env::args().nth(2).as_deref() == Some("--ram");
    let mut result = "TIMEOUT";
    for _ in 0..if ram_protocol { 12000 } else { 4000 } {
        play_slice(ctx, 0);
        let c = &*ctx;
        if ram_protocol {
            if let Some(status) = ram_result(c.eram, c.eram_size) {
                result = status;
                break;
            }
            continue;
        }
        let pc = usize::from(c.pc);
        if rom.get(pc..pc + 2) == Some(&[0x18, 0xfe]) && pc > 0 && rom[pc - 1] == 0x40 {
            match (c.bc.word, c.de.word, c.hl.word) {
                (0x305, 0x80d, 0x1522) => {
                    result = "PASS";
                    break;
                }
                (0x4242, 0x4242, 0x4242) => {
                    result = "FAIL";
                    break;
                }
                _ => {}
            }
        }
        let serial = OUTPUT.with_borrow(|s| {
            if s.ends_with(b"Passed all tests\n")
                || s.ends_with(b"Passed\n")
                || s.ends_with(&[3, 5, 8, 13, 21, 34])
            {
                Some("PASS")
            } else if s.windows(6).any(|x| x == b"Failed") || s.ends_with(&[0x42; 6]) {
                Some("FAIL")
            } else {
                None
            }
        });
        if let Some(status) = serial {
            result = status;
            break;
        }
    }
    if result != "PASS" {
        eprintln!("HRAM {:02x?}", core::slice::from_raw_parts((*ctx).hram, 12));
    }
    println!(
        "{} pc={:04x} serial={:?}",
        result,
        (*ctx).pc,
        OUTPUT.with_borrow(|s| String::from_utf8_lossy(s).into_owned())
    );
    gb_context_destroy(ctx);
    crate::ppu::strip_mem = [core::ptr::null_mut(); 12];
}

// Blargg result protocol in cartridge RAM, independent of the current bus mapping.
unsafe fn ram_result(ptr: *const u8, size: usize) -> Option<&'static str> {
    assert!(!ptr.is_null() && size >= 8192);
    let bytes = core::slice::from_raw_parts(ptr, 8192);
    if bytes[1..4] != [0xde, 0xb0, 0x61] || bytes[0] == 0x80 {
        return None;
    }
    let text = bytes[4..].split(|&x| x == 0).next().unwrap();
    println!("RAM {} {:?}", bytes[0], String::from_utf8_lossy(text));
    Some(if bytes[0] == 0 { "PASS" } else { "FAIL" })
}
