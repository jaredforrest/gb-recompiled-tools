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
