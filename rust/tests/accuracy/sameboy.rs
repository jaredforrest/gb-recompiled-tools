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

struct Comparison {
    reference: Machine,
    cart: *mut u8,
    ram: *mut u8,
    regs: *mut [u16; 6],
    ctx: *mut GBContext,
}
impl Comparison {
    unsafe fn initialize_case(&self, rng: &mut Stream) {
        let Self { ctx, regs, ram, .. } = *self;
        let wram = core::slice::from_raw_parts_mut((*ctx).wram, 8192);
        for x in &mut *wram {
            *x = rng.next() as u8;
        }
        ram.copy_from_nonoverlapping(wram.as_ptr(), 8192);
        (*ctx).af.word = rng.next() & 0xfff0;
        (*ctx).unpack_flags();
        (*ctx).bc.word = rng.next();
        (*ctx).de.word = rng.next();
        (*ctx).hl.word = 0xc000 | (rng.next() & 8191);
        (*ctx).sp = 0xd000;
        (*ctx).pc = 0x200;
        *regs = [
            (*ctx).af.word,
            (*ctx).bc.word,
            (*ctx).de.word,
            (*ctx).hl.word,
            (*ctx).sp,
            (*ctx).pc,
        ];
    }

    unsafe fn write_instruction(&self, bytes: [u8; 3]) -> usize {
        let Self { ctx, cart, .. } = *self;
        let pc = usize::from((*ctx).pc);
        assert!(pc >= 0x200 && pc + 3 <= 0x4000);
        (*ctx)
            .rom
            .add(pc)
            .copy_from_nonoverlapping(bytes.as_ptr(), 3);
        cart.add(pc).copy_from_nonoverlapping(bytes.as_ptr(), 3);
        pc
    }

    unsafe fn run_case(
        &self,
        seed: u64,
        case: usize,
        rng: &mut Stream,
        coverage: &mut [bool; 512],
    ) -> u32 {
        self.initialize_case(rng);
        let Self {
            ctx,
            regs,
            ram,
            reference: g,
            ..
        } = *self;
        let mut total = 0;
        for step in 0..128 {
            let bytes = rng.sequence_step(case, step, &*ctx);
            let pc = self.write_instruction(bytes);
            coverage[if bytes[0] == 0xcb {
                256 + bytes[1] as usize
            } else {
                bytes[0] as usize
            }] = true;
            let ticks = gb_debug_step(ctx, GB_EXECUTION_INTERPRETER);
            let reference = GB_run(g);
            let f = (*ctx).f_z << 7 | (*ctx).f_n << 6 | (*ctx).f_h << 5 | (*ctx).f_c << 4;
            let actual = [
                u16::from_be_bytes([(*ctx).af.bytes().a, f]),
                (*ctx).bc.word,
                (*ctx).de.word,
                (*ctx).hl.word,
                (*ctx).sp,
                (*ctx).pc,
            ];
            let label =
                || format!("seed={seed} case={case} step={step} pc={pc:04x} bytes={bytes:02x?}");
            assert_eq!(actual, *regs, "{}", label());
            assert_eq!(ticks * 2, reference, "{}", label());
            assert!(
                core::slice::from_raw_parts((*ctx).wram, 8192)
                    == core::slice::from_raw_parts(ram, 8192),
                "WRAM {}",
                label()
            );
            total += ticks;
        }
        total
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
    let pair = Comparison {
        ctx,
        cart,
        ram,
        regs,
        reference: g,
    };
    for case in 0..1024 {
        total += pair.run_case(seed, case, &mut rng, &mut coverage);
    }
    pair.serial_phases();
    pair.compare_ports();
    let base = coverage[..256].iter().filter(|&&x| x).count();
    let cb = coverage[256..].iter().filter(|&&x| x).count();
    assert_eq!(cb, 256);
    println!("PASS serial_phases=64 seed={seed} sequences=1024 steps=131072 cycles={total} base={base} cb={cb}");
    GB_free(g);
    GB_dealloc(g);
}
