// One process per probe. The emulation core and the PPU cache are single-owner.
extern "C" {
    fn GB_set_rgb_encode_callback(g: Machine, cb: unsafe extern "C" fn(Machine, u8, u8, u8) -> u32);
    fn GB_run_frame(g: Machine) -> u64;
}
unsafe extern "C" fn shade(_: Machine, r: u8, _: u8, _: u8) -> u32 {
    3 - u32::from(r) / 85
}
unsafe fn storage(g: Machine, index: i32, min: usize) -> *mut u8 {
    let mut size = 0;
    let p = GB_get_direct_access(g, index, &mut size, core::ptr::null_mut());
    assert!(!p.is_null() && size >= min);
    p
}
pub unsafe fn hardware() {
    let mode = std::env::args().nth(1).unwrap();
    let rom = if mode == "rom" {
        std::fs::read(std::env::args().nth(2).unwrap()).unwrap()
    } else {
        vec![0; 32768]
    };
    let allocation = GB_alloc();
    assert!(!allocation.is_null());
    let g = GB_init(allocation, 2);
    assert!(!g.is_null());
    let mut pixels = vec![u32::MAX; 256 * 224];
    GB_set_pixels_output(g, pixels.as_mut_ptr());
    GB_set_rgb_encode_callback(g, shade);
    GB_set_turbo_mode(g, true, false);
    GB_load_rom_from_buffer(g, rom.as_ptr(), rom.len());
    GB_write_memory(g, 0xff50, 1);
    GB_write_memory(g, 0xffff, 0);
    GB_write_memory(g, 0xff40, 0);
    *GB_get_registers(g) = [0x01b0, 0x13, 0xd8, 0x14d, 0xfffe, 0x100];
    if mode == "rom" {
        run_cartridge(g);
    } else {
        let ctx = gb_context_create(cartridge::cart_default_config());
        assert!(!ctx.is_null() && gb_context_load_rom(ctx, rom.as_ptr(), rom.len()));
        gb_context_reset(ctx, true);
        let mut strips: [[crate::ppu::Strip; 12]; 12] = core::mem::zeroed();
        for (i, block) in strips.iter_mut().enumerate() {
            crate::ppu::strip_mem[i] = block.as_mut_ptr().cast();
        }
        crate::ppu::track_video(ctx.cast());
        gb_write8(ctx, 0xff40, 0);
        let pair = Pair(g, ctx);
        pair.write(0xff0f, 0);
        pair.write(0xff04, 0);
        match mode.as_str() {
            "reads" => pair.reads(),
            "dma" => pair.dma(),
            "irq" => pair.interrupts(),
            "timer" => pair.timer_irq(),
            "ppu" | "control" | "aligned" | "aligned-control" | "guest" | "guest-control" => pair
                .display(
                    pixels.as_mut_ptr(),
                    mode.ends_with("control"),
                    mode.starts_with("aligned"),
                    mode.starts_with("guest"),
                ),
            "bus" => pair.dma_bus(),
            "apu" => pair.audio(),
            _ => panic!("unknown mode"),
        }
        gb_context_destroy(ctx);
        crate::ppu::strip_mem = [core::ptr::null_mut(); 12];
    }
    GB_free(g);
    GB_dealloc(g);
}
struct Pair(Machine, *mut GBContext);
impl Pair {
    unsafe fn write(&self, addr: u16, value: u8) {
        GB_write_memory(self.0, addr, value);
        gb_write8(self.1, addr, value);
    }
    unsafe fn read(&self, addr: u16) -> (u8, u8) {
        (GB_read_memory(self.0, addr), gb_read8(self.1, addr))
    }
    // Use real instructions in HRAM so DMA cannot block instruction fetch.
    unsafe fn step(&self, op: u8, arg: u8, a: u8) {
        let c = self.1;
        let r = GB_get_registers(self.0);
        (*r)[5] = 0xff80;
        (*c).pc = 0xff80;
        (*r)[0] = u16::from(a) << 8;
        (*c).af.word = (*r)[0];
        (*c).unpack_flags();
        self.write(0xff80, op);
        self.write(0xff81, arg);
        let reference = GB_run(self.0);
        let cycles = gb_debug_step(c, GB_EXECUTION_INTERPRETER);
        assert_eq!(cycles * 2, reference, "opcode {op:x}");
        assert_eq!((*c).pc, (*r)[5], "instruction boundary");
        gb_sync(c);
    }
    unsafe fn idle(&self, n: usize) {
        for _ in 0..n {
            self.step(0, 0, 0);
        }
    }
}

unsafe fn run_cartridge(g: Machine) {
    // Test cartridges set up their own devices. Supply ordinary DMG entry registers.
    for (addr, v) in [
        (0xff26, 0x80),
        (0xff24, 0x77),
        (0xff25, 0xf3),
        (0xff47, 0xfc),
        (0xff40, 0x91),
    ] {
        GB_write_memory(g, addr, v);
    }
    let ram = storage(g, 2, 8192);
    for _ in 0..12000 {
        GB_run_frame(g);
        if ram_result(ram, 8192).is_some() {
            break;
        }
    }
}
