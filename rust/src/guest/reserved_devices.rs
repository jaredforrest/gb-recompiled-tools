// A compiled reservation excludes DMA, serial activity, timer edges and
// deliverable interrupts. The CPU owns these cursors. No peripheral
// worker reads the reservation, the divider or the audio offset.
#[cfg(any(div_stamp, audio_prefix))]
#[inline(always)]
fn divider_at(base: u16, elapsed: u32) -> u16 {
    base.wrapping_add(elapsed as u16)
}

#[cfg(div_stamp)]
#[inline(always)]
unsafe fn reserved_div(ctx: *mut GBContext, addr: u16) -> Option<u8> {
    if addr != 0xff04 || !reserved_io(ctx) || (*ctx).config.model != GB_MODEL_DMG {
        return None;
    }
    let elapsed = s3_cpu.span - (*ctx).safe_ticks;
    Some((divider_at((*ctx).div_counter, elapsed) >> 8) as u8)
}

#[cfg(audio_prefix)]
static mut AUDIO_PREFIX: u32 = 0;

#[cfg(audio_prefix)]
#[inline(always)]
unsafe fn reserved_audio(ctx: *mut GBContext, addr: u16, value: u8) -> bool {
    if !(0xff10..=0xff3f).contains(&addr) || addr == 0xff26 || !reserved_io(ctx) {
        return false;
    }
    if capture_audio(ctx) == 0 || (*ctx).apu.is_null() {
        return false;
    }
    // Advance the APU to the actual bus strobe before applying the
    // register command. NR52 and reads still commit the full window.
    let elapsed = s3_cpu.span - (*ctx).safe_ticks;
    let dots = elapsed - AUDIO_PREFIX;
    if dots != 0 {
        let div = divider_at((*ctx).div_counter, AUDIO_PREFIX);
        advance_tick_audio(ctx, div, dots, dots, 0);
        AUDIO_PREFIX = elapsed;
    }
    bus_write_device(ctx, addr, value);
    true
}

// When the reservation ends, PPU and DIV still receive all elapsed
// cycles. Audio receives only the suffix after the last strobe.
#[cfg(audio_prefix)]
#[inline(always)]
unsafe fn audio_suffix(div: u16, cpu: u32, system: u32) -> (u16, u32, u32) {
    let used = AUDIO_PREFIX;
    AUDIO_PREFIX = 0;
    (divider_at(div, used), cpu - used, system - used)
}

#[cfg(all(test, div_stamp))]
mod stamp_tests {
    use super::{gb_read8, gb_write8, s3_cpu, s3_leave, GBContext, GB_MODEL_DMG};
    #[test]
    fn divider_reads_wrap_and_reset_commits_once() {
        let _guard = super::super::ppu::tile_tests::VIDEO
            .lock()
            .expect("exclusive video");
        // SAFETY: The video lock serializes CPU reservations. Local IO and context
        // remain live through s3_leave. No PPU or audio callbacks are installed.
        unsafe {
            let mut cpu: GBContext = core::mem::zeroed();
            let mut io = [0u8; 129];
            cpu.io = io.as_mut_ptr();
            cpu.config.model = GB_MODEL_DMG;
            let c = &raw mut cpu;
            cpu.div_counter = 0xfff0;
            s3_cpu.owner = c;
            s3_cpu.span = 1024;
            for elapsed in [1, 15, 16, 17, 271, 272, 1023] {
                cpu.safe_ticks = 1024 - elapsed;
                assert_eq!(gb_read8(c, 0xff04), ((0xfff0 + elapsed) >> 8) as u8);
                assert_eq!(cpu.div_counter, 0xfff0);
                assert_eq!(cpu.cycles, 0);
            }
            gb_write8(c, 0xff04, 0x80);
            assert_eq!(cpu.cycles, 1023);
            assert_eq!(cpu.div_counter, 0);
            s3_leave(c);
            assert_eq!(cpu.cycles, 1023);
        }
    }
}

#[cfg(all(test, audio_prefix, div_stamp))]
#[test]
fn audio_writes_and_div_read_share_one_window() {
    let _guard = super::ppu::tile_tests::VIDEO
        .lock()
        .expect("exclusive video");
    // SAFETY: The video lock provides exclusive CPU and APU access. The local
    // buffers outlive the reservation and its final synchronous audio drain.
    unsafe {
        let mut cpu: GBContext = core::mem::zeroed();
        let mut apu: super::audio::GBAudio = core::mem::zeroed();
        let mut io = [0u8; 129];
        cpu.io = io.as_mut_ptr();
        cpu.config.model = GB_MODEL_DMG;
        cpu.apu = (&raw mut apu).cast();
        cpu.callbacks.on_audio_sample = Some(ink_sample);
        apu.nr52 = 0x80;
        let ctx = &raw mut cpu;
        cpu.div_counter = 0xffdd;
        s3_cpu.owner = ctx;
        s3_cpu.span = 256;
        cpu.safe_ticks = 256;
        gbrt_timed_bus_write8(ctx, 0xff25, 0x12, 11);
        gbrt_timed_bus_write8(ctx, 0xff1c, 0x40, 11);
        assert_eq!(apu.sample_timer, 23);
        // DIV wraps on the read strobe, one cycle before the instruction ends.
        assert_eq!(gbrt_timed_bus_read8(ctx, 0xff04, 11), 0);
        assert_eq!(cpu.cycles, 0);
        assert_eq!(cpu.safe_ticks, 220);
        assert_eq!(gb_read8(ctx, 0xff25), 0x12);
        assert_eq!(cpu.div_counter, 1);
        assert_eq!(cpu.cycles, 36);
        s3_leave(ctx);
        gbrt_audio_sync(ctx);
        assert_eq!(apu.sample_timer, 36);
        assert_eq!({ AUDIO_PREFIX }, 0);
    }
}
