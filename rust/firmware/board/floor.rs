// The stage is read at runtime to keep the executable layout constant.
#[inline(always)]
pub(crate) fn stage() -> u32 {
    // SAFETY: STAGE is an aligned static u32 initialized by the route generator and never written.
    unsafe { core::ptr::addr_of!(STAGE).read_volatile() }
}

unsafe fn signature(ptr: *const u8, len: usize, mut h: u32) -> u32 {
    for &byte in core::slice::from_raw_parts(ptr, len) {
        h = (h ^ u32::from(byte)).wrapping_mul(16777619);
    }
    h
}

// Outside the timed slice. Audio registers and pixels can differ in the
// deliberately incomplete stages. Check the gameplay state independently.
unsafe fn checkpoint(ctx: *mut GBContext, row: u32, stats: &Stats) {
    let c = &*ctx;
    let regs = [
        c.af.word, c.bc.word, c.de.word, c.hl.word, c.sp, c.pc,
        c.f_z as u16, c.f_n as u16, c.f_h as u16, c.f_c as u16,
        c.ime as u16, c.ime_pending as u16,
    ];
    let mut h = signature(regs.as_ptr().cast(), 24, 2166136261);
    h = signature(c.wram, 8192, h);
    if !c.eram.is_null() {
        h = signature(c.eram, c.eram_size, h);
    }
    h = signature(c.vram, 8192, h);
    h = signature(c.io, 16, h);
    h = signature(c.io.add(64), 65, h);
    h = signature(c.oam, 160, h);
    h = signature(c.hram, 127, h);
    let image = (&raw const (*c.ppu.cast::<GBPPU>()).framebuffer).cast();
    printf(
        b"FLOOR stage=%u row=%u state=%08x image=%08x samples=%u interp=%llu halt=%llu\n\0"
            .as_ptr().cast(),
        stage(), row, h, signature(image, 23040, 2166136261),
        super::super::audio::samples, stats.interpreted as u64, stats.halt,
    );
}
