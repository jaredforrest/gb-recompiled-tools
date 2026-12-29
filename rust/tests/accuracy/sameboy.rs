// Host-only interface to the pinned SameBoy Core. GB_registers_t is a
// six-word union on the little-endian hosts supported by this project.
type Machine = *mut core::ffi::c_void;
extern "C" {
    fn GB_alloc() -> Machine;
    fn GB_init(g: Machine, model: i32) -> Machine;
    fn GB_load_rom_from_buffer(g: Machine, rom: *const u8, len: usize);
    fn GB_run(g: Machine) -> u32;
    fn GB_get_registers(g: Machine) -> *mut [u16; 6];
    fn GB_get_direct_access(g: Machine, access: i32, len: *mut usize, bank: *mut u16) -> *mut u8;
    fn GB_read_memory(g: Machine, addr: u16) -> u8;
    fn GB_write_memory(g: Machine, addr: u16, x: u8);
    fn GB_set_rendering_disabled(g: Machine, disabled: bool);
    fn GB_set_pixels_output(g: Machine, pixels: *mut u32);
    fn GB_set_turbo_mode(g: Machine, on: bool, no_skip: bool);
    fn GB_free(g: Machine);
    fn GB_dealloc(g: Machine);
}
struct Stream(u64);
impl Stream {
    fn next(&mut self) -> u16 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x as u16
    }
    fn instruction(&mut self, hl: u16, sp: u16) -> [u8; 3] {
        let mut op = self.next() as u8;
        if self.next() & 7 == 0 {
            let sub = self.next() as u8;
            return [
                0xcb,
                if sub & 7 == 6 && !(0xc000..0xe000).contains(&hl) {
                    sub ^ 1
                } else {
                    sub
                },
                0,
            ];
        }
        let operand = self.next();
        let addr = 0xc000 | (operand & 8191);
        let mem = (0xc000..0xe000).contains(&hl);
        if op == 0xcb {
            let mut sub = operand as u8;
            if !mem && sub & 7 == 6 {
                sub ^= 1;
            }
            return [op, sub, 0];
        }
        match op {
            0x40..=0xbf if op != 0x76 && (mem || op & 7 != 6 && op >> 3 & 7 != 6) => {}
            0x22 | 0x2a | 0x32 | 0x3a | 0x34..=0x36 if mem => {}
            0x00
            | 0x04..=0x07
            | 0x09
            | 0x0c..=0x0f
            | 0x14..=0x17
            | 0x19
            | 0x1c..=0x1f
            | 0x23..=0x27
            | 0x29
            | 0x2b..=0x2f
            | 0x37
            | 0x39
            | 0x3c..=0x3f
            | 0xc6
            | 0xce
            | 0xd6
            | 0xde
            | 0xe6
            | 0xee
            | 0xf6
            | 0xfe
            | 0xf8 => {}
            0xc5 | 0xd5 | 0xe5 | 0xf5 if sp >= 0xc002 => {}
            0xc1 | 0xd1 | 0xe1 | 0xf1 if sp <= 0xdffe => {}
            0xe8 if (0xc000..0xe000).contains(&sp.wrapping_add_signed(operand as i8 as i16)) => {}
            0xea | 0xfa => return [op, addr as u8, (addr >> 8) as u8],
            _ => {
                if operand & 3 == 0 {
                    return [0x21, addr as u8, (addr >> 8) as u8];
                }
                if operand & 3 == 1 {
                    return [
                        0xcb,
                        ((operand >> 8) as u8 & 0xf8) | if mem { 6 } else { 7 },
                        0,
                    ];
                }
                op = 0x80 | ((operand >> 8) as u8 & 0x38) | 7;
            }
        }
        [op, operand as u8, (operand >> 8) as u8]
    }
}
pub unsafe fn differential() {
    let seed = std::env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(20261227u64);
    assert_ne!(seed, 0);
    let mut rng = Stream(seed);
    let mut rom = vec![0u8; 32768];
    let storage = GB_alloc();
    assert!(!storage.is_null());
    let g = GB_init(storage, 2);
    assert!(!g.is_null());
    GB_load_rom_from_buffer(g, rom.as_ptr(), rom.len());
    GB_set_turbo_mode(g, true, false);
    let mut pixels = vec![0u32; 256 * 224];
    GB_set_pixels_output(g, pixels.as_mut_ptr());
    GB_set_rendering_disabled(g, true);
    GB_write_memory(g, 0xff50, 1);
    GB_write_memory(g, 0xff40, 0);
    GB_write_memory(g, 0xffff, 0);
    let regs = GB_get_registers(g);
    let mut size = 0;
    let cart = GB_get_direct_access(g, 0, &mut size, core::ptr::null_mut());
    assert_eq!(size, 32768);
    let ram = GB_get_direct_access(g, 1, &mut size, core::ptr::null_mut());
    assert_eq!(size, 8192);
    let mut cpu: GBContext = core::mem::zeroed();
    let ctx = &raw mut cpu;
    let mut io = [0u8; 129];
    let mut wram = [0u8; 8192];
    cpu.rom = rom.as_mut_ptr();
    cpu.rom_size = rom.len();
    cpu.config.model = GB_MODEL_DMG;
    cpu.config.enable_serial = true;
    cpu.io = io.as_mut_ptr();
    cpu.wram = wram.as_mut_ptr();
    cpu.wram_bank = 1;
    let mut coverage = [false; 512];
    let mut total = 0;
    for case in 0..1024 {
        for x in &mut wram {
            *x = rng.next() as u8;
        }
        ram.copy_from_nonoverlapping(wram.as_ptr(), 8192);
        cpu.af.word = rng.next() & 0xfff0;
        cpu.unpack_flags();
        cpu.bc.word = rng.next();
        cpu.de.word = rng.next();
        cpu.hl.word = 0xc000 | (rng.next() & 8191);
        cpu.sp = 0xd000;
        cpu.pc = 0x200;
        *regs = [
            cpu.af.word,
            cpu.bc.word,
            cpu.de.word,
            cpu.hl.word,
            cpu.sp,
            cpu.pc,
        ];
        for step in 0..128 {
            // Reset and configure the timer through real instructions on both machines.
            let bytes = match step {
                0 => [0x3e, 0, 0],
                1 => [0xe0, 7, 0],
                2 => [0xe0, 4, 0],
                3 => [0x3e, rng.next() as u8, 0],
                4 => [0xe0, 5, 0],
                5 => [0x3e, rng.next() as u8, 0],
                6 => [0xe0, 6, 0],
                7 => [0x3e, 4 + (case % 4) as u8, 0],
                8 => [0xe0, 7, 0],
                _ if step % 8 == 6 => [0xf0, 4, 0],
                _ if step % 8 == 7 => [0xf0, 5, 0],
                // Keep targets inside ROM0 so neither model needs a mapper.
                _ if step % 13 == 0 => {
                    let cond = usize::from(rng.next() % 5);
                    let offset = (rng.next() & 31) as u8;
                    if rng.next() & 1 == 0 {
                        [[0x18, 0x20, 0x28, 0x30, 0x38][cond], offset, 0]
                    } else {
                        let [lo, hi] = (cpu.pc + 3 + u16::from(offset)).to_le_bytes();
                        [[0xc3, 0xc2, 0xca, 0xd2, 0xda][cond], lo, hi]
                    }
                }
                _ => rng.instruction(cpu.hl.word, cpu.sp),
            };
            let pc = usize::from(cpu.pc);
            assert!(pc >= 0x200 && pc + 3 <= 0x4000);
            cpu.rom.add(pc).copy_from_nonoverlapping(bytes.as_ptr(), 3);
            cart.add(pc).copy_from_nonoverlapping(bytes.as_ptr(), 3);
            coverage[if bytes[0] == 0xcb {
                256 + bytes[1] as usize
            } else {
                bytes[0] as usize
            }] = true;
            let ticks = gb_debug_step(ctx, GB_EXECUTION_INTERPRETER);
            let reference = GB_run(g);
            let f = cpu.f_z << 7 | cpu.f_n << 6 | cpu.f_h << 5 | cpu.f_c << 4;
            let actual = [
                u16::from_be_bytes([cpu.af.bytes().a, f]),
                cpu.bc.word,
                cpu.de.word,
                cpu.hl.word,
                cpu.sp,
                cpu.pc,
            ];
            let label =
                || format!("seed={seed} case={case} step={step} pc={pc:04x} bytes={bytes:02x?}");
            assert_eq!(actual, *regs, "{}", label());
            assert_eq!(ticks * 2, reference, "{}", label());
            assert!(
                wram == core::slice::from_raw_parts(ram, 8192),
                "WRAM {}",
                label()
            );
            total += ticks;
        }
    }

    // Independently test the divider phase with aligned writes to SC.
    // Reset DIV, vary the write slot, then poll the transfer bit until it clears.
    for phase in 0..64 {
        cpu.pc = 0x200;
        (*regs)[5] = cpu.pc;
        for step in 0..500 {
            let bytes = match step {
                0 => [0xaf, 0, 0],
                1 => [0xe0, 2, 0],
                2 => [0xe0, 4, 0],
                3 => [0x3e, 0x81, 0],
                i if i < phase + 4 => [0, 0, 0],
                i if i == phase + 4 => [0xe0, 2, 0],
                _ => [0xf0, 2, 0],
            };
            let pc = cpu.pc as usize;
            assert!(pc >= 0x200 && pc + 3 <= 0x4000);
            cpu.rom.add(pc).copy_from_nonoverlapping(bytes.as_ptr(), 3);
            cart.add(pc).copy_from_nonoverlapping(bytes.as_ptr(), 3);
            let ticks = gb_debug_step(ctx, GB_EXECUTION_INTERPRETER);
            assert_eq!(GB_run(g), ticks * 2);
            if bytes[0] == 0xf0 {
                let a = cpu.af.bytes().a;
                assert_eq!(
                    a,
                    ((*regs)[0] >> 8) as u8,
                    "SC phase {phase} step {step} DIV {}",
                    cpu.div_counter
                );
                if a & 128 == 0 {
                    break;
                }
            }
            assert!(step < 499);
        }
    }
    // Compare unused DMG ports and the TAC mask on live reads. Avoid
    // writes that unmap a boot ROM or change LCD or DMA state.
    for offset in [3, 7, 8, 9, 10, 11, 12, 13, 14, 0x4c, 0x57, 0x60, 0x7f] {
        let addr = 0xff00 | offset;
        for value in [0, 1, 0x55, 0xaa, 0xff] {
            GB_write_memory(g, addr, value);
            gb_write8(ctx, addr, value);
            assert_eq!(
                gb_read8(ctx, addr),
                GB_read_memory(g, addr),
                "port {addr:04x} write {value:02x}"
            );
        }
    }
    let base = coverage[..256].iter().filter(|&&x| x).count();
    let cb = coverage[256..].iter().filter(|&&x| x).count();
    assert_eq!(cb, 256);
    println!("PASS serial_phases=64 seed={seed} sequences=1024 steps=131072 cycles={total} base={base} cb={cb}");
    GB_free(g);
    GB_dealloc(g);
}
