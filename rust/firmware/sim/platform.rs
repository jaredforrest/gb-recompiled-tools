// Deterministic single-core consumer for testing queued audio on Xtensa.
#[cfg(audio_stream)]
pub(crate) unsafe fn notify_raster() {
    #[cfg(video_events)]
    super::video_events::consume();
    #[cfg(ppu_worker)]
    super::super::ppu_job::consume();
    super::super::audio_job::consume();
}
extern "C" {
    static _binary_input_gb_start: u8;
    fn measure(ctx: *mut GBContext, pad: u8) -> u64;
}
unsafe fn source() -> *const u8 {
    core::ptr::addr_of!(_binary_input_gb_start)
}
static mut MONO: u32 = 0;
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn game_audio_submit(p: *const i16, n: usize) {
    let mut hash = MONO;
    let mut i = 0;
    while i < n {
        hash = hash
            .wrapping_mul(33)
            .wrapping_add(u32::from(*p.add(i) as u16));
        i += 1;
    }
    MONO = hash;
}
unsafe fn snapshot(c: &GBContext, digest: &mut u32) {
    let cpu = [
        c.af.word,
        c.bc.word,
        c.de.word,
        c.hl.word,
        c.sp,
        c.pc,
        c.f_z as u16,
        c.f_n as u16,
        c.f_h as u16,
        c.f_c as u16,
        c.ime as u16,
        c.ime_pending as u16,
    ];
    let mut mix = |p: *const u8, n: usize| {
        for i in 0..n {
            *digest = (*digest ^ u32::from(*p.add(i))).wrapping_mul(16777619);
        }
    };
    mix(cpu.as_ptr().cast(), 24);
    mix(c.wram, 8192);
    if !c.eram.is_null() {
        mix(c.eram, c.eram_size)
    }
    mix(c.vram, 8192);
    mix(c.io, 129);
    mix(c.oam, 160);
    mix(c.hram, 127);
    mix((&raw const (*c.ppu.cast::<GBPPU>()).framebuffer).cast(), 23040);
}
unsafe fn execute(ctx: *mut GBContext) {
    use super::super::audio::samples;
    let mut frame = 0;
    let mut digest = 2166136261u32;
    for (j, row) in ROUTE.iter().enumerate() {
        samples = 0;
        let mut total = 0u64;
        for i in 0..row.count {
            let pair = measure(ctx, row.keys(i));
            #[cfg(tick_profile)]
            for row in crate::PROFILE {
                let [a,b,c,d,e,f,g,h] = row;
                printf(b"TICKS %u %u %u %u %u %u %u %u\n\0".as_ptr().cast(),a,b,c,d,e,f,g,h);
            }
            #[cfg(event_count)]
            {
                let [a,b,c,d,e,f,g,h] = crate::EVENTS;
                printf(b"EVENTS %u %u %u %u %u %u %u %u\n\0".as_ptr().cast(),a,b,c,d,e,f,g,h);
            }
            total += u64::from(pair as u32);
            frame += 1;
            printf(b"T %u %u\n\0".as_ptr().cast(), frame, (pair >> 32) as u32);
        }
        assert_eq!((*ctx).has_unimplemented_interpreter_opcode, 0);
        snapshot(&*ctx, &mut digest);
        printf(
            b"R %u %llu %u %04x state=%08x mono=%08x\n\0"
                .as_ptr()
                .cast(),
            j + 1,
            total,
            samples,
            (*ctx).pc as u32,
            digest,
            MONO,
        );
        vTaskDelay(1);
    }
}
