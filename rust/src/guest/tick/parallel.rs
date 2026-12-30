// Only dispatch a settled DMG interval. DMA, serial, timers and DIV
// have already advanced on the CPU. The PPU cannot initiate DMG HDMA.
// The audio callback is the private PCM sink, never a guest callback.
#[inline]
unsafe fn parallel_devices(c: *mut GBContext, ticks: u32, div: u16) -> bool {
    if ticks < 4096 || (*c).ppu.is_null() || (*c).hdma.cpu_stall_cycles != 0 {
        return false;
    }
    if (*c).cycles.wrapping_sub((*c).last_sync_cycles) != ticks
        || !(*c).ppu_trace_file.is_null()
        || capture_audio(c) == 0
        || *(*c).io.add(0x40) & 128 == 0
    {
        return false;
    }
    super::audio_job::finish();
    super::ppu_job::publish(c);
    // Match the existing stream's DIV and block boundaries but perform
    // the mixing locally while the other core advances the LCD.
    advance_tick_audio(c, div, ticks, ticks, 0);
    super::audio_job::finish();
    super::ppu_job::join();
    true
}
