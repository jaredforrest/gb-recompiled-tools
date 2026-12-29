#[no_mangle]
pub static mut samples: u32 = 0;
static mut ink_block: [i16; 512] = [0; 512];
static mut ink_rate: InkRate = InkRate {
    sum: 0,
    phase: 0,
    fill: 0,
};
#[inline(always)]
unsafe extern "C" fn emit_mono(r: *mut InkRate, l: i16, right: i16) {
    let mono = (i32::from(l) + i32::from(right)) / 2;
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
