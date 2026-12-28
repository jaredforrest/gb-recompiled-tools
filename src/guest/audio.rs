use super::state::*;
extern "C" {
    fn gb_audio_callback(ctx: *mut GBContext, left: i16, right: i16);
    static mut g_audio_stats: AudioStats;
    fn game_audio_submit(_: *const i16, _: usize);
    fn calloc(_: usize, _: usize) -> *mut ::core::ffi::c_void;
    fn free(_: *mut ::core::ffi::c_void);
    fn fclose(_: *mut ::core::ffi::c_void) -> i32;
    fn printf(_: *const ::core::ffi::c_char, ...) -> i32;
    fn fopen(
        _: *const ::core::ffi::c_char,
        _: *const ::core::ffi::c_char,
    ) -> *mut ::core::ffi::c_void;
    fn fwrite(
        _: *const ::core::ffi::c_void,
        _: usize,
        _: usize,
        _: *mut ::core::ffi::c_void,
    ) -> usize;
    fn memset(_: *mut ::core::ffi::c_void, _: i32, _: usize) -> *mut ::core::ffi::c_void;
    fn memcpy(
        _: *mut ::core::ffi::c_void,
        _: *const ::core::ffi::c_void,
        _: usize,
    ) -> *mut ::core::ffi::c_void;
    fn abs(_: i32) -> i32;
}
pub type FILE = ();
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBAudio {
    pub ch1: Channel1,
    pub ch2: Channel2,
    pub ch3: Channel3,
    pub ch4: Channel4,
    pub nr50: u8,
    pub nr51: u8,
    pub nr52: u8,
    pub fs_timer: u32,
    pub fs_step: i32,
    pub sample_timer: u32,
    pub sample_period: u32,
    pub sample_phase: u32,
    pub hp_prev_in_l: i32,
    pub hp_prev_in_r: i32,
    pub hp_prev_out_l: i32,
    pub hp_prev_out_r: i32,
    pub last_output_left: i16,
    pub last_output_right: i16,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Channel4 {
    pub nr41: u8,
    pub nr42: u8,
    pub nr43: u8,
    pub nr44: u8,
    pub length_counter: i32,
    pub length_enabled: bool,
    pub volume: i32,
    pub env_timer: i32,
    pub lfsr: u16,
    pub enabled: bool,
    pub accum: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Channel3 {
    pub nr30: u8,
    pub nr31: u8,
    pub nr32: u8,
    pub nr33: u8,
    pub nr34: u8,
    pub wave_ram: [u8; 16],
    pub freq: u16,
    pub length_counter: i32,
    pub length_enabled: bool,
    pub enabled: bool,
    pub wave_pos: i32,
    pub timer: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Channel2 {
    pub nr21: u8,
    pub nr22: u8,
    pub nr23: u8,
    pub nr24: u8,
    pub freq: u16,
    pub length_counter: i32,
    pub length_enabled: bool,
    pub volume: i32,
    pub env_timer: i32,
    pub enabled: bool,
    pub timer: u32,
    pub wave_pos: i32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Channel1 {
    pub nr10: u8,
    pub nr11: u8,
    pub nr12: u8,
    pub nr13: u8,
    pub nr14: u8,
    pub freq: u16,
    pub length_counter: i32,
    pub length_enabled: bool,
    pub volume: i32,
    pub env_timer: i32,
    pub enabled: bool,
    pub sweep_timer: i32,
    pub shadow_freq: u16,
    pub sweep_enabled: bool,
    pub sweep_subtracted: u8,
    pub timer: u32,
    pub wave_pos: i32,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct InkRate {
    pub sum: i32,
    pub phase: u32,
    pub fill: u32,
}
#[inline]
unsafe extern "C" fn gbrt_note_audio_sample(ctx: *mut GBContext) {}
#[inline]
unsafe extern "C" fn audio_stats_sample_generated() {
    if g_audio_stats.enabled {
        g_audio_stats.samples_generated = g_audio_stats.samples_generated.wrapping_add(1);
        g_audio_stats.total_samples_generated =
            g_audio_stats.total_samples_generated.wrapping_add(1);
    }
}
static mut g_audio_debug_enabled: bool = false;
static mut g_audio_debug_trace_enabled: bool = false;
static mut g_debug_audio_file: *mut ::core::ffi::c_void =
    ::core::ptr::null::<::core::ffi::c_void>() as *mut ::core::ffi::c_void;
static mut g_debug_audio_trace_file: *mut ::core::ffi::c_void =
    ::core::ptr::null::<::core::ffi::c_void>() as *mut ::core::ffi::c_void;
static mut g_debug_sample_count: i32 = 0;
static mut g_debug_capture_limit_samples: i32 = 44100 * 10;
static mut g_debug_audio_buffer: [i16; 4096] = [0; 4096];
static mut g_debug_audio_buffer_count: i32 = 0;
static mut g_debug_trace_total_samples: u64 = 0;
static mut g_debug_trace_window_samples: u32 = 0;
static mut g_debug_trace_window_nonzero: u32 = 0;
static mut g_debug_trace_window_channel_nonzero: [u32; 4] = [0, 0, 0, 0];
static mut g_debug_trace_window_peak: i32 = 0;
static mut g_debug_trace_first_nonzero_logged: bool = false;
unsafe extern "C" fn audio_debug_capture_flush() {
    if g_debug_audio_file.is_null() || g_debug_audio_buffer_count == 0 {
        return;
    }
    fwrite(
        &raw mut g_debug_audio_buffer as *mut i16 as *const ::core::ffi::c_void,
        ::core::mem::size_of::<i16>() as usize,
        (g_debug_audio_buffer_count as usize).wrapping_mul(2),
        g_debug_audio_file,
    );
    g_debug_audio_buffer_count = 0;
}
unsafe extern "C" fn audio_debug_capture_reset() {
    audio_debug_capture_flush();
    if !g_debug_audio_file.is_null() {
        fclose(g_debug_audio_file);
        g_debug_audio_file =
            ::core::ptr::null_mut::<::core::ffi::c_void>() as *mut ::core::ffi::c_void;
    }
    g_debug_sample_count = 0;
    g_debug_audio_buffer_count = 0;
    g_debug_trace_total_samples = 0;
    g_debug_trace_window_samples = 0;
    g_debug_trace_window_nonzero = 0;
    memset(
        &raw mut g_debug_trace_window_channel_nonzero as *mut u32 as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[u32; 4]>() as usize,
    );
    g_debug_trace_window_peak = 0;
    g_debug_trace_first_nonzero_logged = false;
    if !g_debug_audio_trace_file.is_null() {
        fclose(g_debug_audio_trace_file);
        g_debug_audio_trace_file =
            ::core::ptr::null_mut::<::core::ffi::c_void>() as *mut ::core::ffi::c_void;
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_set_debug(enabled: bool) {
    if enabled as i32 != g_audio_debug_enabled as i32 {
        audio_debug_capture_reset();
    }
    g_audio_debug_enabled = enabled;
    if enabled {
        printf(
            b"[AUDIO] Debug audio capture enabled\n\0" as *const u8 as *const ::core::ffi::c_char,
        );
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_set_debug_capture_seconds(seconds: u32) {
    if seconds == 0 {
        g_debug_capture_limit_samples = 44100 * 10;
    } else {
        let mut sample_limit: u64 = (seconds as u64).wrapping_mul(44100);
        if sample_limit > 0x7fffffff {
            sample_limit = 0x7fffffff as ::core::ffi::c_ulonglong as u64;
        }
        g_debug_capture_limit_samples = sample_limit as i32;
    };
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_set_debug_trace(enabled: bool) {
    if enabled as i32 != g_audio_debug_trace_enabled as i32 {
        audio_debug_capture_reset();
    }
    g_audio_debug_trace_enabled = enabled;
    if enabled {
        printf(b"[AUDIO] Debug audio trace enabled\n\0" as *const u8 as *const ::core::ffi::c_char);
    }
}
unsafe extern "C" fn audio_debug_dump_state(
    ctx: *mut GBContext,
    apu: *mut GBAudio,
    reason: *const ::core::ffi::c_char,
) {
    if !g_audio_debug_trace_enabled {
        return;
    }
}
static DUTY_CYCLES: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 0],
];
static NOISE_DIVISORS: [i32; 8] = [8, 16, 32, 48, 64, 80, 96, 112];
unsafe extern "C" fn audio_channel1_pcm(apu: *const GBAudio) -> u8 {
    if apu.is_null() || !(*apu).ch1.enabled || (*apu).nr52 as i32 & 0x80 == 0 {
        return 0;
    }
    let duty: u8 = ((*apu).ch1.nr11 as i32 >> 6) as u8;
    return (if DUTY_CYCLES[duty as usize][((*apu).ch1.wave_pos & 7) as usize] as i32 != 0 {
        ((*apu).ch1.volume & 0xf) as u8 as i32
    } else {
        0
    }) as u8;
}
unsafe extern "C" fn audio_channel2_pcm(apu: *const GBAudio) -> u8 {
    if apu.is_null() || !(*apu).ch2.enabled || (*apu).nr52 as i32 & 0x80 == 0 {
        return 0;
    }
    let duty: u8 = ((*apu).ch2.nr21 as i32 >> 6) as u8;
    return (if DUTY_CYCLES[duty as usize][((*apu).ch2.wave_pos & 7) as usize] as i32 != 0 {
        ((*apu).ch2.volume & 0xf) as u8 as i32
    } else {
        0
    }) as u8;
}
unsafe extern "C" fn audio_channel3_pcm(apu: *const GBAudio) -> u8 {
    if apu.is_null() || !(*apu).ch3.enabled || (*apu).nr52 as i32 & 0x80 == 0 {
        return 0;
    }
    let wave_byte = (*apu).ch3.wave_ram[(((*apu).ch3.wave_pos & 31) / 2) as usize];
    let sample: u8 = (if (*apu).ch3.wave_pos & 1 != 0 {
        wave_byte as i32 & 0xf
    } else {
        wave_byte as i32 >> 4
    }) as u8;
    match (*apu).ch3.nr32 as i32 >> 5 & 0x3 {
        0 => return 0,
        1 => return sample,
        2 => return (sample as i32 >> 1) as u8,
        3 => return (sample as i32 >> 2) as u8,
        _ => {}
    }
    return 0;
}
unsafe extern "C" fn audio_channel4_pcm(apu: *const GBAudio) -> u8 {
    if apu.is_null() || !(*apu).ch4.enabled || (*apu).nr52 as i32 & 0x80 == 0 {
        return 0;
    }
    return (if (*apu).ch4.lfsr as i32 & 1 == 0 {
        ((*apu).ch4.volume & 0xf) as u8 as i32
    } else {
        0
    }) as u8;
}
fn calc_sweep(ch: &mut Channel1) -> u16 {
    let delta = ch.shadow_freq >> (ch.nr10 & 7);
    if ch.nr10 & 8 != 0 {
        ch.sweep_subtracted = 1;
        ch.shadow_freq - delta
    } else {
        ch.shadow_freq + delta
    }
}

// Between a length edge and the following sequencer step, enabling the
// counter immediately clocks it. A simultaneous trigger can reload it again.
fn write_length(
    count: &mut i32,
    enabled: &mut bool,
    playing: &mut bool,
    control: u8,
    extra: bool,
    maximum: i32,
) {
    let enable = control & 0x40 != 0;
    if extra && enable && !*enabled && *count > 0 {
        *count -= 1;
        if *count == 0 {
            *playing = false;
        }
    }
    *enabled = enable;
    if control & 0x80 != 0 && *count == 0 {
        *count = maximum - i32::from(extra && enable);
    }
}

impl Channel3 {
    // Frequency writes change the reload value, not an interval already underway.
    fn period(&self) -> u32 {
        if self.freq == 0 {
            oscillator_period(self.nr33, self.nr34, 2)
        } else {
            u32::from(self.freq)
        }
    }
    fn step(&mut self, cycles: u32) {
        self.timer = self.timer.wrapping_add(cycles);
        while self.timer as i32 >= self.period() as i32 {
            self.timer -= self.period();
            self.wave_pos = (self.wave_pos + 1) & 31;
            self.freq = oscillator_period(self.nr33, self.nr34, 2) as u16;
        }
    }
    fn wave_address(&self, addr: u16, dmg: bool) -> Option<usize> {
        if !self.enabled {
            Some(usize::from(addr & 15))
        } else if !dmg || self.timer < 2 {
            Some(self.wave_pos as usize / 2)
        } else {
            None
        }
    }
    fn retrigger(&mut self, dmg: bool) {
        let remaining = self.period().wrapping_sub(self.timer);
        if dmg && self.enabled && remaining == 2 {
            let index = ((self.wave_pos as usize + 1) & 31) / 2;
            if index < 4 {
                self.wave_ram[0] = self.wave_ram[index];
            } else {
                let start = index & !3;
                self.wave_ram.copy_within(start..start + 4, 0);
            }
        }
        // The first fetch has six extra dots. Start beyond the two-dot
        // access window so wave RAM stays locked until a real fetch.
        self.timer = 2;
        self.freq = oscillator_period(self.nr33, self.nr34, 2) as u16 + 8;
        self.wave_pos = 0;
        self.enabled = self.nr30 & 0x80 != 0;
    }
}
// A zero period reloads the timer without changing the volume.
unsafe extern "C" fn step_envelope(timer: *mut i32, volume: *mut i32, env_reg: u8) {
    let (timer, volume) = (&mut *timer, &mut *volume);
    if *timer > 0 {
        *timer -= 1;
        if *timer == 0 {
            let period = (i32::from(env_reg) & 7) as u8;
            if period as i32 > 0 {
                *timer = period as i32;
                let increasing = i32::from(env_reg) & 8 != 0;
                if increasing as i32 != 0 && *volume < 15 {
                    *volume += 1;
                } else if !increasing && *volume > 0 {
                    *volume -= 1;
                }
            } else {
                *timer = 8;
            }
        }
    }
}
unsafe extern "C" fn audio_reset_timing_state(apu: *mut GBAudio) {
    (*apu).fs_timer = 0;
    (*apu).fs_step = 7;
    (*apu).sample_timer = 0;
    (*apu).sample_phase = 0;
    (*apu).last_output_left = 0;
    (*apu).last_output_right = 0;
}
// DIV clocks length at 256 Hz, sweep at 128 Hz and envelopes at 64 Hz.
unsafe extern "C" fn audio_clock_frame_sequencer(apu: *mut GBAudio) {
    (*apu).fs_step = (*apu).fs_step + 1 & 7;
    if (*apu).fs_step & 1 == 0 {
        // The four channel layouts differ, but the length clock is shared.
        macro_rules! clock_length {
            ($ch:expr) => {
                if $ch.length_enabled as i32 != 0 && $ch.length_counter > 0 {
                    $ch.length_counter -= 1;
                    if $ch.length_counter == 0 {
                        $ch.enabled = false;
                    }
                }
            };
        }
        clock_length!((*apu).ch1);
        clock_length!((*apu).ch2);
        clock_length!((*apu).ch3);
        clock_length!((*apu).ch4);
    }
    if (*apu).fs_step == 2 || (*apu).fs_step == 6 {
        let ch1 = &mut (*apu).ch1;
        if ch1.sweep_enabled as i32 != 0 && ch1.enabled as i32 != 0 {
            ch1.sweep_timer -= 1;
            if ch1.sweep_timer <= 0 {
                let period: u8 = (ch1.nr10 as i32 >> 4 & 0x7) as u8;
                ch1.sweep_timer = if period as i32 == 0 { 8 } else { period as i32 };
                if period != 0 {
                    let new_freq: u16 = calc_sweep(ch1);
                    if new_freq > 2047 {
                        ch1.enabled = false;
                    } else if ch1.nr10 & 7 != 0 {
                        ch1.shadow_freq = new_freq;
                        ch1.nr13 = (new_freq as i32 & 0xff) as u8;
                        ch1.nr14 = (ch1.nr14 as i32 & !(0x7) | new_freq as i32 >> 8 & 0x7) as u8;
                        // A second overflow check disables the channel without updating the shadow again.
                        if calc_sweep(ch1) as i32 > 2047 {
                            ch1.enabled = false;
                        }
                    }
                }
            }
        }
    }
    if (*apu).fs_step == 7 {
        if (*apu).ch1.enabled {
            step_envelope(
                &raw mut (*apu).ch1.env_timer,
                &raw mut (*apu).ch1.volume,
                (*apu).ch1.nr12,
            );
        }
        if (*apu).ch2.enabled {
            step_envelope(
                &raw mut (*apu).ch2.env_timer,
                &raw mut (*apu).ch2.volume,
                (*apu).ch2.nr22,
            );
        }
        if (*apu).ch4.enabled {
            step_envelope(
                &raw mut (*apu).ch4.env_timer,
                &raw mut (*apu).ch4.volume,
                (*apu).ch4.nr42,
            );
        }
    }
}
fn audio_apply_highpass(input: i32, prev_in: &mut i32, prev_out: &mut i32) -> i16 {
    const HP_R: i64 = 32640;
    let output: i32 = input - *prev_in + (HP_R * i64::from(*prev_out) >> 15) as i32;
    *prev_in = input;
    *prev_out = output;
    output.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_create() -> *mut ::core::ffi::c_void {
    let apu: *mut GBAudio = calloc(1, ::core::mem::size_of::<GBAudio>() as usize) as *mut GBAudio;
    if apu.is_null() {
        return ::core::ptr::null_mut::<::core::ffi::c_void>();
    }
    (*apu).sample_period = 95;
    return apu as *mut ::core::ffi::c_void;
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_destroy(apu: *mut ::core::ffi::c_void) {
    audio_debug_capture_reset();
    free(apu);
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_reset(apu_ptr: *mut ::core::ffi::c_void) {
    let apu: *mut GBAudio = apu_ptr as *mut GBAudio;
    audio_debug_capture_reset();
    memset(
        apu as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBAudio>() as usize,
    );
    audio_reset_timing_state(apu);
    (*apu).sample_period = 95;
    (*apu).ch1.nr10 = 0x80;
    (*apu).ch1.nr11 = 0xbf;
    (*apu).ch1.nr12 = 0xf3;
    (*apu).ch1.nr14 = 0xbf;
    (*apu).ch2.nr21 = 0x3f;
    (*apu).ch2.nr22 = 0;
    (*apu).ch2.nr24 = 0xbf;
    (*apu).ch3.nr30 = 0x7f;
    (*apu).ch3.nr31 = 0xff;
    (*apu).ch3.nr32 = 0x9f;
    (*apu).ch3.nr34 = 0xbf;
    (*apu).ch4.nr41 = 0xff;
    (*apu).ch4.nr42 = 0;
    (*apu).ch4.nr43 = 0;
    (*apu).ch4.nr44 = 0xbf;
    (*apu).nr50 = 0x77;
    (*apu).nr51 = 0xf3;
    (*apu).nr52 = 0xf1;
    audio_debug_dump_state(
        ::core::ptr::null_mut::<GBContext>(),
        apu,
        b"reset\0" as *const u8 as *const ::core::ffi::c_char,
    );
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_get_samples(
    audio: *mut ::core::ffi::c_void,
    left: *mut i16,
    right: *mut i16,
) {
    let apu: *mut GBAudio = audio as *mut GBAudio;
    if !left.is_null() {
        *left = (if !apu.is_null() {
            (*apu).last_output_left as i32
        } else {
            0
        }) as i16;
    }
    if !right.is_null() {
        *right = (if !apu.is_null() {
            (*apu).last_output_right as i32
        } else {
            0
        }) as i16;
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_cycles_until_sample(audio: *const ::core::ffi::c_void) -> u32 {
    let apu: *const GBAudio = audio as *const GBAudio;
    if apu.is_null() || (*apu).nr52 as i32 & 0x80 == 0 {
        return u32::MAX;
    }
    let phase_until_sample: u32 = 4194304u32.wrapping_sub((*apu).sample_phase);
    let cycles: u32 = phase_until_sample
        .wrapping_add(44100u32)
        .wrapping_sub(1u32)
        .wrapping_div(44100);
    return if cycles > 0 { cycles } else { 1 };
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_read_pcm12(audio: *mut ::core::ffi::c_void) -> u8 {
    let apu: *const GBAudio = audio as *const GBAudio;
    return ((audio_channel2_pcm(apu) as i32) << 4 | audio_channel1_pcm(apu) as i32) as u8;
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_read_pcm34(audio: *mut ::core::ffi::c_void) -> u8 {
    let apu: *const GBAudio = audio as *const GBAudio;
    return ((audio_channel4_pcm(apu) as i32) << 4 | audio_channel3_pcm(apu) as i32) as u8;
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_state_size() -> usize {
    return ::core::mem::size_of::<GBAudio>() as usize;
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_save_state(
    apu: *const ::core::ffi::c_void,
    out_data: *mut ::core::ffi::c_void,
    size: usize,
) -> bool {
    if apu.is_null() || out_data.is_null() || size != ::core::mem::size_of::<GBAudio>() as usize {
        return false;
    }
    memcpy(out_data, apu, ::core::mem::size_of::<GBAudio>() as usize);
    return true;
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_load_state(
    apu: *mut ::core::ffi::c_void,
    data: *const ::core::ffi::c_void,
    size: usize,
) -> bool {
    if apu.is_null() || data.is_null() || size != ::core::mem::size_of::<GBAudio>() as usize {
        return false;
    }
    memcpy(apu, data, ::core::mem::size_of::<GBAudio>() as usize);
    return true;
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_audio_read(ctx: *mut GBContext, addr: u16) -> u8 {
    let apu: *mut GBAudio = (*ctx).apu as *mut GBAudio;
    if apu.is_null() {
        return 0xff;
    }
    if addr as i32 >= 0xff30 && addr as i32 <= 0xff3f {
        let ch = &(*apu).ch3;
        return ch
            .wave_address(addr, (*ctx).config.model == GB_MODEL_DMG)
            .map_or(0xff, |i| ch.wave_ram[i]);
    }
    match addr as i32 {
        0xff10 => {
            return ((*apu).ch1.nr10 as i32 | 0x80) as u8;
        }
        0xff11 => {
            return ((*apu).ch1.nr11 as i32 | 0x3f) as u8;
        }
        0xff12 => return (*apu).ch1.nr12,
        0xff13 => return 0xff,
        0xff14 => {
            return ((*apu).ch1.nr14 as i32 | 0xbf) as u8;
        }
        0xff15 => return 0xff,
        0xff16 => {
            return ((*apu).ch2.nr21 as i32 | 0x3f) as u8;
        }
        0xff17 => return (*apu).ch2.nr22,
        0xff18 => return 0xff,
        0xff19 => {
            return ((*apu).ch2.nr24 as i32 | 0xbf) as u8;
        }
        0xff1a => {
            return ((*apu).ch3.nr30 as i32 | 0x7f) as u8;
        }
        0xff1b => return 0xff,
        0xff1c => {
            return ((*apu).ch3.nr32 as i32 | 0x9f) as u8;
        }
        0xff1d => return 0xff,
        0xff1e => {
            return ((*apu).ch3.nr34 as i32 | 0xbf) as u8;
        }
        0xff1f => return 0xff,
        0xff20 => {
            return ((*apu).ch4.nr41 as i32 | 0xff) as u8;
        }
        0xff21 => return (*apu).ch4.nr42,
        0xff22 => return (*apu).ch4.nr43,
        0xff23 => {
            return ((*apu).ch4.nr44 as i32 | 0xbf) as u8;
        }
        0xff24 => return (*apu).nr50,
        0xff25 => return (*apu).nr51,
        0xff26 => {
            let mut val: u8 = ((*apu).nr52 as i32 & 0x80 | 0x70) as u8;
            if (*apu).ch1.enabled {
                val = (val as i32 | 0x1) as u8;
            }
            if (*apu).ch2.enabled {
                val = (val as i32 | 0x2) as u8;
            }
            if (*apu).ch3.enabled {
                val = (val as i32 | 0x4) as u8;
            }
            if (*apu).ch4.enabled {
                val = (val as i32 | 0x8) as u8;
            }
            return val;
        }
        _ => return 0xff,
    };
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_audio_write(ctx: *mut GBContext, addr: u16, value: u8) {
    let apu: *mut GBAudio = (*ctx).apu as *mut GBAudio;
    if apu.is_null() {
        return;
    }
    let dmg = (*ctx).config.model == GB_MODEL_DMG;
    let power_on: bool = (*apu).nr52 as i32 & 0x80 != 0;
    if addr as i32 >= 0xff30 && addr as i32 <= 0xff3f {
        if let Some(i) = (*apu).ch3.wave_address(addr, dmg) {
            (*apu).ch3.wave_ram[i] = value;
        }
        return;
    }
    if addr as i32 == 0xff26 {
        let was_powered: bool = (*apu).nr52 as i32 & 0x80 != 0;
        let power_enable: bool = value as i32 & 0x80 != 0;
        (*apu).nr52 = ((*apu).nr52 as i32 & 0xf | value as i32 & 0x80) as u8;
        if !power_enable {
            let a = &mut *apu;
            let wave = a.ch3.wave_ram;
            let lengths = (
                a.ch1.length_counter,
                a.ch2.length_counter,
                a.ch3.length_counter,
                a.ch4.length_counter,
            );
            a.ch1 = core::mem::zeroed();
            a.ch2 = core::mem::zeroed();
            a.ch3 = core::mem::zeroed();
            a.ch4 = core::mem::zeroed();
            a.ch3.wave_ram = wave;
            if dmg {
                (
                    a.ch1.length_counter,
                    a.ch2.length_counter,
                    a.ch3.length_counter,
                    a.ch4.length_counter,
                ) = lengths;
            }
            (*apu).nr50 = 0;
            (*apu).nr51 = 0;
            audio_reset_timing_state(apu);
        } else if !was_powered {
            audio_reset_timing_state(apu);
        }
        audio_debug_dump_state(
            ctx,
            apu,
            if power_enable as i32 != 0 {
                b"nr52-power-on\0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"nr52-power-off\0" as *const u8 as *const ::core::ffi::c_char
            },
        );
        return;
    }
    if !power_on {
        if dmg {
            let len = 64 - i32::from(value & 63);
            match addr {
                0xff11 => (*apu).ch1.length_counter = len,
                0xff16 => (*apu).ch2.length_counter = len,
                0xff1b => (*apu).ch3.length_counter = 256 - i32::from(value),
                0xff20 => (*apu).ch4.length_counter = len,
                _ => {}
            }
        }
        return;
    }
    let extra = (*apu).fs_step & 1 == 0;
    match addr as i32 {
        0xff10 => {
            let ch = &mut (*apu).ch1;
            if ch.sweep_subtracted == 1 && ch.nr10 & 8 != 0 && value & 8 == 0 {
                ch.enabled = false;
            }
            ch.nr10 = value;
        }
        0xff11 => {
            (*apu).ch1.nr11 = value;
            (*apu).ch1.length_counter = 64 - (value as i32 & 0x3f);
        }
        0xff12 => {
            (*apu).ch1.nr12 = value;
            if value as i32 & 0xf8 == 0 {
                (*apu).ch1.enabled = false;
            }
        }
        0xff13 => {
            (*apu).ch1.nr13 = value;
        }
        0xff14 => {
            (*apu).ch1.nr14 = value;
            let channel = &mut (*apu).ch1;
            write_length(
                &mut channel.length_counter,
                &mut channel.length_enabled,
                &mut channel.enabled,
                value,
                extra,
                64,
            );
            if value as i32 & 0x80 != 0 {
                (*apu).ch1.enabled = (*apu).ch1.nr12 as i32 & 0xf8 != 0;

                (*apu).ch1.timer = 0;
                (*apu).ch1.wave_pos = 0;
                (*apu).ch1.volume = (*apu).ch1.nr12 as i32 >> 4;
                (*apu).ch1.env_timer = (*apu).ch1.nr12 as i32 & 0x7;
                if (*apu).ch1.env_timer == 0 {
                    (*apu).ch1.env_timer = 8;
                }
                (*apu).ch1.shadow_freq =
                    ((*apu).ch1.nr13 as i32 | ((*apu).ch1.nr14 as i32 & 0x7) << 8) as u16;
                let sweep_period: u8 = ((*apu).ch1.nr10 as i32 >> 4 & 0x7) as u8;
                (*apu).ch1.sweep_timer = if sweep_period as i32 == 0 {
                    8
                } else {
                    sweep_period as i32
                };
                (*apu).ch1.sweep_subtracted = 0;
                (*apu).ch1.sweep_enabled =
                    sweep_period as i32 > 0 || (*apu).ch1.nr10 as i32 & 0x7 > 0;
                if (*apu).ch1.nr10 as i32 & 0x7 > 0 {
                    if calc_sweep(&mut (*apu).ch1) > 2047 {
                        (*apu).ch1.enabled = false;
                    }
                }
                audio_debug_dump_state(
                    ctx,
                    apu,
                    b"trigger-ch1\0" as *const u8 as *const ::core::ffi::c_char,
                );
            }
        }
        0xff16 => {
            (*apu).ch2.nr21 = value;
            (*apu).ch2.length_counter = 64 - (value as i32 & 0x3f);
        }
        0xff17 => {
            (*apu).ch2.nr22 = value;
            if value as i32 & 0xf8 == 0 {
                (*apu).ch2.enabled = false;
            }
        }
        0xff18 => {
            (*apu).ch2.nr23 = value;
        }
        0xff19 => {
            (*apu).ch2.nr24 = value;
            let channel = &mut (*apu).ch2;
            write_length(
                &mut channel.length_counter,
                &mut channel.length_enabled,
                &mut channel.enabled,
                value,
                extra,
                64,
            );
            if value as i32 & 0x80 != 0 {
                (*apu).ch2.enabled = (*apu).ch2.nr22 as i32 & 0xf8 != 0;

                (*apu).ch2.timer = 0;
                (*apu).ch2.wave_pos = 0;
                (*apu).ch2.volume = (*apu).ch2.nr22 as i32 >> 4;
                (*apu).ch2.env_timer = (*apu).ch2.nr22 as i32 & 0x7;
                if (*apu).ch2.env_timer == 0 {
                    (*apu).ch2.env_timer = 8;
                }
                audio_debug_dump_state(
                    ctx,
                    apu,
                    b"trigger-ch2\0" as *const u8 as *const ::core::ffi::c_char,
                );
            }
        }
        0xff1a => {
            (*apu).ch3.nr30 = value;
            if value as i32 & 0x80 == 0 {
                (*apu).ch3.enabled = false;
            }
        }
        0xff1b => {
            (*apu).ch3.nr31 = value;
            (*apu).ch3.length_counter = 256 - value as i32;
        }
        0xff1c => {
            (*apu).ch3.nr32 = value;
        }
        0xff1d => {
            let ch = &mut (*apu).ch3;
            ch.nr33 = value;
        }
        0xff1e => {
            let ch = &mut (*apu).ch3;
            ch.nr34 = value;
            let channel = &mut (*apu).ch3;
            write_length(
                &mut channel.length_counter,
                &mut channel.length_enabled,
                &mut channel.enabled,
                value,
                extra,
                256,
            );
            if value & 128 != 0 {
                channel.retrigger(dmg);
                audio_debug_dump_state(
                    ctx,
                    apu,
                    b"trigger-ch3\0" as *const u8 as *const ::core::ffi::c_char,
                );
            }
        }
        0xff20 => {
            (*apu).ch4.nr41 = value;
            (*apu).ch4.length_counter = 64 - (value as i32 & 0x3f);
        }
        0xff21 => {
            (*apu).ch4.nr42 = value;
            if value as i32 & 0xf8 == 0 {
                (*apu).ch4.enabled = false;
            }
        }
        0xff22 => {
            (*apu).ch4.nr43 = value;
        }
        0xff23 => {
            (*apu).ch4.nr44 = value;
            let channel = &mut (*apu).ch4;
            write_length(
                &mut channel.length_counter,
                &mut channel.length_enabled,
                &mut channel.enabled,
                value,
                extra,
                64,
            );
            if value as i32 & 0x80 != 0 {
                (*apu).ch4.enabled = (*apu).ch4.nr42 as i32 & 0xf8 != 0;

                (*apu).ch4.accum = 0;
                (*apu).ch4.volume = (*apu).ch4.nr42 as i32 >> 4;
                (*apu).ch4.env_timer = (*apu).ch4.nr42 as i32 & 0x7;
                if (*apu).ch4.env_timer == 0 {
                    (*apu).ch4.env_timer = 8;
                }
                (*apu).ch4.lfsr = 0x7fff;
                audio_debug_dump_state(
                    ctx,
                    apu,
                    b"trigger-ch4\0" as *const u8 as *const ::core::ffi::c_char,
                );
            }
        }
        0xff24 => {
            (*apu).nr50 = value;
        }
        0xff25 => {
            (*apu).nr51 = value;
        }
        _ => {}
    };
}
#[inline(always)]
fn advance_wave(timer: &mut u32, position: &mut i32, cycles: u32, period: u32, mask: i32) {
    *timer = timer.wrapping_add(cycles);
    while *timer >= period {
        *timer -= period;
        *position = (*position + 1) & mask;
    }
}
fn oscillator_period(low: u8, high: u8, scale: u32) -> u32 {
    let frequency = u32::from(low) | (u32::from(high & 7) << 8);
    (2048 - frequency) * scale
}
fn audio_step_channels(apu: &mut GBAudio, cycles: u32) {
    let GBAudio {
        ch1, ch2, ch3, ch4, ..
    } = apu;
    if ch1.enabled {
        advance_wave(
            &mut ch1.timer,
            &mut ch1.wave_pos,
            cycles,
            oscillator_period(ch1.nr13, ch1.nr14, 4),
            7,
        );
    }
    if ch2.enabled {
        advance_wave(
            &mut ch2.timer,
            &mut ch2.wave_pos,
            cycles,
            oscillator_period(ch2.nr23, ch2.nr24, 4),
            7,
        );
    }
    if ch3.enabled {
        ch3.step(cycles);
    }
    if ch4.enabled {
        let period = ((NOISE_DIVISORS[usize::from(ch4.nr43 & 7)] as u32) << (ch4.nr43 >> 4)).max(8);
        let elapsed = ch4.accum.wrapping_add(cycles);
        let mut steps = elapsed / period;
        ch4.accum = elapsed % period;
        while steps > 0 {
            steps -= 1;
            let feedback = u16::from(ch4.lfsr & 1 != (ch4.lfsr >> 1) & 1);
            ch4.lfsr = (ch4.lfsr >> 1) | (feedback << 14);
            if ch4.nr43 & 8 != 0 {
                ch4.lfsr = (ch4.lfsr & !0x40) | (feedback << 6);
            }
        }
    }
}
#[rustfmt::skip]
unsafe extern "C" fn audio_emit_sample(ctx: *mut GBContext, apu: *mut GBAudio) {
    audio_stats_sample_generated();
    gbrt_note_audio_sample(ctx);
    let mut left: i16 = 0;
    let mut right: i16 = 0;
    let mut ch1_mix: i32 = 0;
    let mut ch2_mix: i32 = 0;
    let mut ch3_mix: i32 = 0;
    let mut ch4_mix: i32 = 0;
    if (*apu).ch1.enabled as i32 != 0 && (*apu).ch1.nr12 as i32 & 0xf0 != 0 {
        let duty: i32 = (*apu).ch1.nr11 as i32 >> 6 & 3;
        let first_pulse_wave_polarity: i32 = if DUTY_CYCLES[duty as usize][(*apu).ch1.wave_pos as usize] as i32 != 0 {
            1
        } else {
            -1
        };
        ch1_mix = (*apu).ch1.volume * first_pulse_wave_polarity;
        if (*apu).nr51 as i32 & 0x1 != 0 {
            right = (right as i32 + ch1_mix) as i16;
        }
        if (*apu).nr51 as i32 & 0x10 != 0 {
            left = (left as i32 + ch1_mix) as i16;
        }
    }
    if (*apu).ch2.enabled as i32 != 0 && (*apu).ch2.nr22 as i32 & 0xf0 != 0 {
        let duty: i32 = (*apu).ch2.nr21 as i32 >> 6 & 3;
        let second_pulse_wave_direction: i32 = if DUTY_CYCLES[duty as usize][(*apu).ch2.wave_pos as usize] as i32 != 0 {
                1
            } else {
                -1
            };
        ch2_mix = (*apu).ch2.volume * second_pulse_wave_direction;
        if (*apu).nr51 as i32 & 0x2 != 0 {
            right = (right as i32 + ch2_mix) as i16;
        }
        if (*apu).nr51 as i32 & 0x20 != 0 {
            left = (left as i32 + ch2_mix) as i16;
        }
    }
    if (*apu).ch3.enabled as i32 != 0 && (*apu).ch3.nr30 as i32 & 0x80 != 0 {
        let packed_wave_bytes = (*apu).ch3.wave_ram[((*apu).ch3.wave_pos / 2) as usize];
        let mut sample: u8 = (if (*apu).ch3.wave_pos & 1 != 0 {
            packed_wave_bytes as i32 & 0xf
        } else {
            packed_wave_bytes as i32 >> 4
        }) as u8;
        match (*apu).ch3.nr32 as i32 >> 5 & 3 {
            0 => {
                sample = 8;
            }
            2 => {
                sample = (sample as i32 >> 1) as u8;
            }
            3 => {
                sample = (sample as i32 >> 2) as u8;
            }
            _ => {}
        }
        ch3_mix = sample as i32 - 8;
        if (*apu).nr51 as i32 & 0x4 != 0 {
            right = (right as i32 + ch3_mix) as i16;
        }
        if (*apu).nr51 as i32 & 0x40 != 0 {
            left = (left as i32 + ch3_mix) as i16;
        }
    }
    if (*apu).ch4.enabled as i32 != 0 && (*apu).ch4.nr42 as i32 & 0xf0 != 0 {
        let noise_polarity: i32 = if (*apu).ch4.lfsr as i32 & 1 == 0 {
            1
        } else {
            -1
        };
        ch4_mix = (*apu).ch4.volume * noise_polarity;
        if (*apu).nr51 as i32 & 0x8 != 0 {
            right = (right as i32 + ch4_mix) as i16;
        }
        if (*apu).nr51 as i32 & 0x80 != 0 {
            left = (left as i32 + ch4_mix) as i16;
        }
    }
    let vol_l: i32 = (*apu).nr50 as i32 >> 4 & 7;
    let vol_r: i32 = (*apu).nr50 as i32 & 7;
    let mixed_left = i32::from(left) * (vol_l + 1) * 64;
    let mixed_right = i32::from(right) * (vol_r + 1) * 64;
    left = audio_apply_highpass(
        mixed_left,
        &mut (*apu).hp_prev_in_l,
        &mut (*apu).hp_prev_out_l,
    );
    right = audio_apply_highpass(
        mixed_right,
        &mut (*apu).hp_prev_in_r,
        &mut (*apu).hp_prev_out_r,
    );
    (*apu).last_output_left = left;
    (*apu).last_output_right = right;
    if g_audio_debug_trace_enabled {
        let nonzero: bool = left as i32 != 0 || right as i32 != 0;
        let mut peak: i32 = abs(left as i32) as i32;
        if abs(right as i32) as i32 > peak {
            peak = abs(right as i32) as i32;
        }
        g_debug_trace_total_samples = g_debug_trace_total_samples.wrapping_add(1);
        g_debug_trace_window_samples = g_debug_trace_window_samples.wrapping_add(1);
        if nonzero {
            g_debug_trace_window_nonzero = g_debug_trace_window_nonzero.wrapping_add(1);
        }
        if ch1_mix != 0 {
            g_debug_trace_window_channel_nonzero[0] =
                g_debug_trace_window_channel_nonzero[0].wrapping_add(1);
        }
        if ch2_mix != 0 {
            g_debug_trace_window_channel_nonzero[1] =
                g_debug_trace_window_channel_nonzero[1].wrapping_add(1);
        }
        if ch3_mix != 0 {
            g_debug_trace_window_channel_nonzero[2] =
                g_debug_trace_window_channel_nonzero[2].wrapping_add(1);
        }
        if ch4_mix != 0 {
            g_debug_trace_window_channel_nonzero[3] =
                g_debug_trace_window_channel_nonzero[3].wrapping_add(1);
        }
        if peak > g_debug_trace_window_peak {
            g_debug_trace_window_peak = peak;
        }
        if nonzero as i32 != 0 && !g_debug_trace_first_nonzero_logged {
            g_debug_trace_first_nonzero_logged = true;
            audio_debug_dump_state(
                ctx,
                apu,
                b"first-nonzero\0" as *const u8 as *const ::core::ffi::c_char,
            );
        }
        if g_debug_trace_window_samples >= 44100 {
            let second_index: u64 = g_debug_trace_total_samples.wrapping_div(44100);
            audio_debug_dump_state(
                ctx,
                apu,
                b"second-summary\0" as *const u8 as *const ::core::ffi::c_char,
            );
            g_debug_trace_window_samples = 0;
            g_debug_trace_window_nonzero = 0;
            memset(
                &raw mut g_debug_trace_window_channel_nonzero as *mut u32
                    as *mut ::core::ffi::c_void,
                0,
                ::core::mem::size_of::<[u32; 4]>() as usize,
            );
            g_debug_trace_window_peak = 0;
        }
    }
    if g_audio_debug_enabled as i32 != 0 && g_debug_sample_count < g_debug_capture_limit_samples {
        if g_debug_audio_file.is_null() {
            g_debug_audio_file = fopen(
                b"debug_audio.raw\0" as *const u8 as *const ::core::ffi::c_char,
                b"wb\0" as *const u8 as *const ::core::ffi::c_char,
            );
        }
        if !g_debug_audio_file.is_null() {
            g_debug_audio_buffer[(g_debug_audio_buffer_count * 2) as usize] = left;
            g_debug_audio_buffer[(g_debug_audio_buffer_count * 2 + 1) as usize] = right;
            g_debug_audio_buffer_count += 1;
            g_debug_sample_count += 1;
            if g_debug_audio_buffer_count >= 2048 {
                audio_debug_capture_flush();
            }
            if g_debug_sample_count >= g_debug_capture_limit_samples {
                audio_debug_capture_flush();
                printf(
                    b"[AUDIO] Debug capture complete. Wrote %d samples to debug_audio.raw\n\0"
                        as *const u8 as *const ::core::ffi::c_char,
                    g_debug_sample_count,
                );
                fclose(g_debug_audio_file);
                g_debug_audio_file =
                    ::core::ptr::null_mut::<::core::ffi::c_void>() as *mut ::core::ffi::c_void;
                g_debug_audio_buffer_count = 0;
            }
        }
    }
    gb_audio_callback(ctx, left, right);
}
#[no_mangle]
pub static mut samples: u32 = 0;
static mut ink_block: [i16; 512] = [0; 512];
static mut ink_rate: InkRate = InkRate {
    sum: 0,
    phase: 0,
    fill: 0,
};
#[inline(always)]
unsafe fn emit_mono(r: *mut InkRate, l: i16, right: i16) {
    let mono = (i32::from(l) + i32::from(right)) / 2;
    #[cfg(audio_worker)]
    {
        INPUT[FILL] = mono as i16;
        FILL += 1;
        if FILL == CHUNK {
            flush_input();
        }
    }
    #[cfg(not(audio_worker))]
    resample(r, mono);
}

// Filtering and routing remain synchronous. Only the output converter moves.
// The producer owns INPUT. The consumer alone owns OUTPUT_RATE and ink_block.
#[cfg(audio_worker)]
pub(crate) const CHUNK: usize = 256;
#[cfg(audio_worker)]
static mut INPUT: [i16; CHUNK] = [0; CHUNK];
#[cfg(audio_worker)]
static mut FILL: usize = 0;
#[cfg(audio_worker)]
static mut OUTPUT_RATE: InkRate = InkRate {
    sum: 0,
    phase: 0,
    fill: 0,
};

#[cfg(audio_worker)]
pub(crate) unsafe fn flush_input() {
    if FILL != 0 {
        super::gbrt::app::send_mono(core::slice::from_raw_parts((&raw const INPUT).cast(), FILL));
        FILL = 0;
    }
}

#[cfg(audio_worker)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub(crate) unsafe fn consume_mono(input: &[i16]) {
    let mut rate = OUTPUT_RATE;
    for &mono in input {
        resample(&mut rate, i32::from(mono));
    }
    OUTPUT_RATE = rate;
}

#[inline(always)]
unsafe fn resample(r: *mut InkRate, mono: i32) {
    let room: u32 = 882u32.wrapping_sub((*r).phase);
    if room > 625 {
        (*r).sum = (*r).sum + mono * 625;
        (*r).phase = (*r).phase.wrapping_add(625);
    } else {
        let slot = (*r).fill;
        (*r).fill = (*r).fill.wrapping_add(1);
        ink_block[slot as usize] = (((*r).sum + mono * room as i32) / 882) as i16;
        (*r).phase = 625u32.wrapping_sub(room);
        (*r).sum = mono * (*r).phase as i32;
        if (*r).fill == 512 {
            game_audio_submit(&raw mut ink_block as *mut i16, 512);
            (*r).fill = 0;
        }
    };
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn ink_sample(ctx: *mut GBContext, l: i16, right: i16) {
    samples = samples.wrapping_add(1);
    emit_mono(&raw mut ink_rate, l, right);
}
#[inline]
extern "C" fn s3_gain(route: u32, bit: u32) -> u32 {
    // Pack right and left contributions into separate lanes.
    (route >> bit & 1) | ((route >> (4 + bit) & 1) << 16)
}
#[inline]
extern "C" fn noise_steps(mut bits: u32, mut n: u32, narrow: u32) -> u32 {
    while n != 0 {
        // No new feedback bit can reach either tap within six shifts.
        let k = if n > 6 { 6 } else { n };
        let mask: u32 = (1u32 << k).wrapping_sub(1);
        let out: u32 = (bits ^ bits >> 1) & mask;
        bits = bits >> k | out << 15u32.wrapping_sub(k);
        if narrow != 0 {
            bits = bits & !(mask << 7u32.wrapping_sub(k)) | out << 7u32.wrapping_sub(k);
        }
        n = n.wrapping_sub(k);
    }
    return bits;
}
#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
#[rustfmt::skip]
unsafe extern "C" fn s3_audio_block(ctx: *mut GBContext, a: *mut GBAudio, cycles: u32) {
    let mut storage = core::mem::MaybeUninit::<[u32; 88]>::uninit();
    let phase: u32 = (*a).sample_phase as u32;
    let total: u32 = phase.wrapping_add(cycles.wrapping_mul(44100));
    let n: u32 = total >> 22;
    let mut end: u32;
    // One frame-sequencer interval, plus a sentinel for intermediate edges.
    // Initialize just the prefix that the oscillators can reach.
    assert!(n <= 87);
    let ptr = storage.as_mut_ptr().cast::<u32>();
    ptr.write_bytes(0, n as usize + 1);
    let mix = core::slice::from_raw_parts_mut(ptr, n as usize + 1);
    let route: u32 = (*a).nr51 as u32;
    // The trigger clears wave_pos and every pulse edge wraps it to three bits.
    // An edge on the sample boundary belongs to that sample, hence edge - 1.
    if (*a).ch1.enabled {
        let duty_pattern = DUTY_CYCLES[usize::from((*a).ch1.nr11 >> 6)].as_ptr();
        let amplitude: u32 = if (*a).ch1.nr12 as i32 & 240 != 0 {
            s3_gain(route, 0).wrapping_mul((*a).ch1.volume as u32)
        } else {
            0
        };
        let period: i32 = (2048 - ((*a).ch1.nr13 as i32 | ((*a).ch1.nr14 as i32 & 7) << 8)) * 4;
        let mut edge: i32 = period - (*a).ch1.timer as i32;
        let mut pos: u32 = (*a).ch1.wave_pos as u32;
        let mut last: u32 = 0;
        end = 0;
        loop {
            let value: u32 = if *duty_pattern.offset(pos as isize) as i32 != 0 {
                amplitude
            } else {
                amplitude.wrapping_neg()
            };
            mix[end as usize] = mix[end as usize].wrapping_add(value.wrapping_sub(last));
            last = value;
            if edge > cycles as i32 {
                break;
            }
            end = if edge <= 0 {
                0
            } else {
                phase.wrapping_add(((edge - 1) as u32).wrapping_mul(44100)) >> 22
            };
            edge += period;
            pos = pos.wrapping_add(1) & 7;
        }
        (*a).ch1.timer = cycles.wrapping_add(period as u32).wrapping_sub(edge as u32) as u32;
        (*a).ch1.wave_pos = pos as i32;
    }
    if (*a).ch2.enabled {
        let duty_pattern = DUTY_CYCLES[usize::from((*a).ch2.nr21 >> 6)].as_ptr();
        let amplitude: u32 = if (*a).ch2.nr22 as i32 & 240 != 0 {
            s3_gain(route, 1).wrapping_mul((*a).ch2.volume as u32)
        } else {
            0
        };
        let period: i32 = (2048 - ((*a).ch2.nr23 as i32 | ((*a).ch2.nr24 as i32 & 7) << 8)) * 4;
        let mut edge: i32 = period - (*a).ch2.timer as i32;
        let mut pos: u32 = (*a).ch2.wave_pos as u32;
        let mut last: u32 = 0;
        end = 0;
        loop {
            let value: u32 = if *duty_pattern.offset(pos as isize) as i32 != 0 {
                amplitude
            } else {
                amplitude.wrapping_neg()
            };
            mix[end as usize] = mix[end as usize].wrapping_add(value.wrapping_sub(last));
            last = value;
            if edge > cycles as i32 {
                break;
            }
            end = if edge <= 0 {
                0
            } else {
                phase.wrapping_add(((edge - 1) as u32).wrapping_mul(44100)) >> 22
            };
            edge += period;
            pos = pos.wrapping_add(1) & 7;
        }
        (*a).ch2.timer = cycles
            .wrapping_add(period as u32)
            .wrapping_sub(edge as u32) as u32;
        (*a).ch2.wave_pos = pos as i32;
    }
    if (*a).ch3.enabled {
        let level: u32 = ((*a).ch3.nr32 as i32 >> 5 & 3) as u32;
        let gain: u32 = if level != 0 && (*a).ch3.nr30 as i32 & 128 != 0 {
            s3_gain(route, 2)
        } else {
            0
        };
        let shift: u32 = if level != 0 { level.wrapping_sub(1) } else { 0 };
        let period: i32 = (2048 - ((*a).ch3.nr33 as i32 | ((*a).ch3.nr34 as i32 & 7) << 8)) * 2;
        let mut edge = (*a).ch3.period() as i32 - (*a).ch3.timer as i32;
        if edge <= cycles as i32 { (*a).ch3.freq = period as u16; }
        let mut pos: u32 = (*a).ch3.wave_pos as u32;
        let mut last: u32 = 0;
        end = 0;
        loop {
            let byte = (*a).ch3.wave_ram[(pos >> 1) as usize];
            let nibble = (i32::from(byte) >> (!pos & 1).wrapping_mul(4)) & 15;
            let value = gain.wrapping_mul(((nibble >> shift) - 8) as u32);
            mix[end as usize] = mix[end as usize].wrapping_add(value.wrapping_sub(last));
            last = value;
            if edge > cycles as i32 {
                break;
            }
            end = if edge <= 0 {
                0
            } else {
                phase.wrapping_add(((edge - 1) as u32).wrapping_mul(44100)) >> 22
            };
            edge += period;
            pos = pos.wrapping_add(1) & 31;
        }
        (*a).ch3.timer = cycles
            .wrapping_add((*a).ch3.period())
            .wrapping_sub(edge as u32) as u32;
        (*a).ch3.wave_pos = pos as i32;
    }
    if (*a).ch4.enabled {
        let r: u32 = (*a).ch4.nr43 as u32;
        let noise_period: u32 = (NOISE_DIVISORS[(r & 7) as usize] << (r >> 4)) as u32;
        let amplitude: u32 = if (*a).ch4.nr42 as i32 & 240 != 0 {
            s3_gain(route, 3).wrapping_mul((*a).ch4.volume as u32)
        } else {
            0
        };
        let mut bits: u32 = (*a).ch4.lfsr as u32;
        if noise_period <= 32 && bits < 32768 {
            let mut t: u32 = 0;
            let mut acc: u32 = (*a).ch4.accum as u32;
            let mut ph: u32 = phase;
            let mut last: u32 = 0;
            let mut i: u32 = 0;
            while i < n {
                let dt: u32 = 4194304u32
                    .wrapping_add(44100u32)
                    .wrapping_sub(1u32)
                    .wrapping_sub(ph)
                    .wrapping_div(44100);
                ph = ph.wrapping_add(dt.wrapping_mul(44100u32).wrapping_sub(4194304));
                t = t.wrapping_add(dt);
                acc = acc.wrapping_add(dt);
                bits = noise_steps(
                    bits,
                    acc.wrapping_div(noise_period),
                    r & 8,
                );
                acc = acc.wrapping_rem(noise_period);
                let value: u32 = if bits & 1 != 0 {
                    amplitude.wrapping_neg()
                } else {
                    amplitude
                };
                mix[i as usize] = mix[i as usize].wrapping_add(value.wrapping_sub(last));
                last = value;
                i = i.wrapping_add(1);
            }
            acc = acc.wrapping_add(cycles.wrapping_sub(t));
            (*a).ch4.lfsr = noise_steps(
                bits,
                acc.wrapping_div(noise_period),
                r & 8,
            ) as u16;
            (*a).ch4.accum = acc.wrapping_rem(noise_period) as u32;
        } else {
            let mut edge: i32 = noise_period as i32 - (*a).ch4.accum as i32;
            let mut last: u32 = 0;
            end = 0;
            loop {
                let value: u32 = if bits & 1 != 0 {
                    amplitude.wrapping_neg()
                } else {
                    amplitude
                };
                mix[end as usize] = mix[end as usize].wrapping_add(value.wrapping_sub(last));
                last = value;
                if edge > cycles as i32 {
                    break;
                }
                end = if edge <= 0 {
                    0
                } else {
                    phase.wrapping_add(((edge - 1) as u32).wrapping_mul(44100)) >> 22
                };
                let bit: u32 = (bits ^ bits >> 1) & 1;
                bits = bits >> 1 | bit << 14;
                if r & 8 != 0 {
                    bits = bits & !(64) | bit << 6;
                }
                edge = (edge as u32).wrapping_add(noise_period) as i32;
            }
            (*a).ch4.lfsr = bits as u16;
            (*a).ch4.accum = cycles
                .wrapping_add(noise_period)
                .wrapping_sub(edge as u32) as u32;
        }
    }
    if g_audio_stats.enabled {
        g_audio_stats.samples_generated =
            (g_audio_stats.samples_generated as u32).wrapping_add(n) as u32;
        g_audio_stats.total_samples_generated =
            g_audio_stats.total_samples_generated.wrapping_add(n as u64);
    }
    (*a).sample_timer = ((*a).sample_timer as u32).wrapping_add(cycles) as u32;
    (*a).sample_phase = (total & 4194304u32.wrapping_sub(1)) as u32;
    let gl: i32 = (((*a).nr50 as i32 >> 4 & 7) + 1) * 64;
    let gr: i32 = (((*a).nr50 as i32 & 7) + 1) * 64;
    let mut il: i32 = (*a).hp_prev_in_l as i32;
    let mut ir: i32 = (*a).hp_prev_in_r as i32;
    let mut ol: i32 = (*a).hp_prev_out_l as i32;
    let mut orr: i32 = (*a).hp_prev_out_r as i32;
    let mut rate: InkRate = ink_rate;
    // Integrate the edge deltas. The right lane is biased by 128.
    // Equal routing, gains and filter histories permit one mono filter.
    let mut current: u32 = 128;
    if n != 0 && gl == gr && il == ir && ol == orr && route >> 4 == route & 15 {
        let mut bias = ol - il + (-ol >> 8);
        let mut out = 0i16;
        // With enough room we can emit the block without a per-sample flush test.
        if !cfg!(audio_worker) && rate.fill + n < 512 {
            let mut write = (&raw mut ink_block).cast::<i16>().add(rate.fill as usize);
            for &delta in &mix[..n as usize] {
                current = current.wrapping_add(delta);
                il = ((current & 255) as i32 - 128) * gl;
                ol = il + bias;
                bias += -ol >> 8;
                out = ol.clamp(-32768, 32767) as i16;
                let x = out as i32;
                let room = 882 - rate.phase;
                rate.phase += 625;
                if room > 625 {
                    rate.sum += x * 625;
                } else {
                    write.write(((rate.sum + x * room as i32) / 882) as i16);
                    write = write.add(1);
                    rate.phase -= 882;
                    rate.sum = x * rate.phase as i32;
                }
            }
            rate.fill = write.offset_from((&raw mut ink_block).cast::<i16>()) as u32;
        } else {
            for &delta in &mix[..n as usize] {
                current = current.wrapping_add(delta);
                il = ((current & 255) as i32 - 128) * gl;
                ol = il + bias;
                bias += -ol >> 8;
                out = ol.clamp(-32768, 32767) as i16;
                emit_mono(&raw mut rate, out, out);
            }
        }
        (*a).last_output_right = out;
        (*a).last_output_left = (*a).last_output_right;
        ir = il;
        orr = ol;
    } else {
        let mut i_1: u32 = 0;
        while i_1 < n {
            current = current.wrapping_add(mix[i_1 as usize]);
            let l: i32 = (current >> 16) as i16 as i32 * gl;
            let r_0: i32 = ((current & 255) as i32 - 128) * gr;
            ol = l - il + ol + (-ol >> 8);
            orr = r_0 - ir + orr + (-orr >> 8);
            il = l;
            ir = r_0;
            let left: i16 = (if ol > 32767 {
                32767
            } else if ol < -(32768) {
                -(32768)
            } else {
                ol
            }) as i16;
            let right: i16 = (if orr > 32767 {
                32767
            } else if orr < -(32768) {
                -(32768)
            } else {
                orr
            }) as i16;
            emit_mono(&raw mut rate, left, right);
            if i_1.wrapping_add(1) == n {
                (*a).last_output_left = left;
                (*a).last_output_right = right;
            }
            i_1 = i_1.wrapping_add(1);
        }
    }
    ink_rate = rate;
    samples = samples.wrapping_add(n);
    (*a).hp_prev_in_l = il as i32;
    (*a).hp_prev_in_r = ir as i32;
    (*a).hp_prev_out_l = ol as i32;
    (*a).hp_prev_out_r = orr as i32;
}
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn audio_advance(ctx: *mut GBContext, apu: *mut GBAudio, mut cycles: u32) {
    if cycles >= 384
        && cycles <= 8192
        && (*ctx).callbacks.on_audio_sample
            == Some(ink_sample as unsafe extern "C" fn(*mut GBContext, i16, i16) -> ())
        && !g_audio_debug_enabled
        && !g_audio_debug_trace_enabled
    {
        s3_audio_block(ctx, apu, cycles as u32);
        return;
    }
    while cycles > 0 {
        let phase_until_sample: u32 = 4194304u32.wrapping_sub((*apu).sample_phase);
        let mut cycles_until_sample: u32 = phase_until_sample
            .wrapping_add(44100u32)
            .wrapping_sub(1u32)
            .wrapping_div(44100);
        if cycles_until_sample == 0 {
            cycles_until_sample = 1;
        }
        let step: u32 = if cycles < cycles_until_sample {
            cycles
        } else {
            cycles_until_sample
        };
        audio_step_channels(&mut *apu, step);
        (*apu).sample_timer = (*apu).sample_timer.wrapping_add(step);
        (*apu).sample_phase =
            ((*apu).sample_phase as u32).wrapping_add(step.wrapping_mul(44100) as u32) as u32;
        cycles = cycles.wrapping_sub(step);
        if (*apu).sample_phase >= 4194304 {
            (*apu).sample_phase = ((*apu).sample_phase as u32).wrapping_sub(4194304) as u32;
            audio_emit_sample(ctx, apu);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_step(ctx: *mut GBContext, cycles: u32) {
    let apu: *mut GBAudio = if !ctx.is_null() {
        (*ctx).apu as *mut GBAudio
    } else {
        ::core::ptr::null_mut::<GBAudio>()
    };
    if apu.is_null() || (*apu).nr52 as i32 & 0x80 == 0 || cycles == 0 {
        return;
    }
    audio_advance(ctx, apu, cycles);
}
unsafe extern "C" fn audio_cpu_to_system_cycles(
    cpu_cycles: u32,
    double_speed: bool,
    remainder: *mut u8,
) -> u32 {
    if !double_speed {
        return cpu_cycles;
    }
    let system_cycles: u32 = cpu_cycles.wrapping_add(*remainder as u32 & 1) >> 1;
    *remainder = ((*remainder as u32).wrapping_add(cpu_cycles) & 1) as u8;
    return system_cycles;
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_audio_step_timed(
    ctx: *mut GBContext,
    old_div: u16,
    cpu_cycles: u32,
    double_speed: bool,
    system_cycle_remainder: u8,
) {
    let apu: *mut GBAudio = if !ctx.is_null() {
        (*ctx).apu as *mut GBAudio
    } else {
        ::core::ptr::null_mut::<GBAudio>()
    };
    if apu.is_null() || (*apu).nr52 as i32 & 0x80 == 0 || cpu_cycles == 0 {
        return;
    }
    let fs_mask: u16 = ((1) << (if double_speed as i32 != 0 { 13 } else { 12 })) as u16;
    let mut current_div: u16 = old_div;
    let mut remaining: u32 = cpu_cycles;
    let mut remainder: u8 = (system_cycle_remainder as u32 & 1) as u8;
    while remaining > 0 {
        let next_fall: u16 = ((current_div as i32
            | (fs_mask as u32).wrapping_mul(2u32).wrapping_sub(1) as u16 as i32)
            as u32)
            .wrapping_add(1) as u16;
        let mut distance: u32 = (next_fall as i32 - current_div as i32) as u16 as u32;
        if distance == 0 {
            distance = (fs_mask as u32).wrapping_mul(2);
        }
        if distance > remaining {
            audio_advance(
                ctx,
                apu,
                audio_cpu_to_system_cycles(remaining, double_speed, &raw mut remainder),
            );
            break;
        } else {
            if distance > 1 {
                let before_edge: u32 = distance.wrapping_sub(1);
                audio_advance(
                    ctx,
                    apu,
                    audio_cpu_to_system_cycles(before_edge, double_speed, &raw mut remainder),
                );
                current_div = (current_div as u32).wrapping_add(before_edge) as u16;
                remaining = remaining.wrapping_sub(before_edge);
            }
            audio_clock_frame_sequencer(apu);
            audio_advance(
                ctx,
                apu,
                audio_cpu_to_system_cycles(1, double_speed, &raw mut remainder),
            );
            current_div = current_div.wrapping_add(1);
            remaining = remaining.wrapping_sub(1);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_div_tick(
    apu_ptr: *mut ::core::ffi::c_void,
    old_div: u16,
    new_div: u16,
    double_speed: bool,
) {
    if apu_ptr.is_null() {
        return;
    }
    let apu: *mut GBAudio = apu_ptr as *mut GBAudio;
    if (*apu).nr52 as i32 & 0x80 == 0 {
        return;
    }
    let fs_mask: u16 = ((1) << (if double_speed as i32 != 0 { 13 } else { 12 })) as u16;
    let mut current: u16 = old_div;
    let mut cycles_left: u32 = (new_div as i32 - old_div as i32) as u16 as u32;
    while cycles_left > 0 {
        let next_fall: u16 = ((current as i32 | (fs_mask as i32 * 2 - 1) as u16 as i32) + 1) as u16;
        let mut dist: u32 = (next_fall as i32 - current as i32) as u16 as u32;
        if dist == 0 {
            dist = (fs_mask as i32 * 2) as u32;
        }
        if !(cycles_left >= dist) {
            break;
        }
        audio_clock_frame_sequencer(apu);
        current = (current as u32).wrapping_add(dist) as u16;
        cycles_left = cycles_left.wrapping_sub(dist);
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_div_reset(
    apu_ptr: *mut ::core::ffi::c_void,
    old_div: u16,
    double_speed: bool,
) {
    if apu_ptr.is_null() {
        return;
    }
    let apu: *mut GBAudio = apu_ptr as *mut GBAudio;
    if (*apu).nr52 as i32 & 0x80 == 0 {
        return;
    }
    let fs_mask: u16 = ((1) << (if double_speed as i32 != 0 { 13 } else { 12 })) as u16;
    if old_div as i32 & fs_mask as i32 != 0 {
        audio_clock_frame_sequencer(apu);
    }
}

// The boot tone has decayed to silence, but pulse 1 is still active in NR52.
pub(crate) unsafe fn dmg_boot_audio(audio: *mut core::ffi::c_void) {
    if let Some(apu) = audio.cast::<GBAudio>().as_mut() {
        apu.ch1.enabled = true;
        apu.ch1.length_counter = 64;
    }
}
