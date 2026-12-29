// A null context is reserved for the worker with the fixed InkBoy sink.
// Oscillator, sequencer and sample boundaries are identical on both cores.
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub(super) unsafe fn advance_interval(
    ctx: *mut GBContext,
    apu: *mut GBAudio,
    old_div: u16,
    cpu_cycles: u32,
    double_speed: bool,
    system_cycle_remainder: u8,
) {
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
