#[inline(always)]
unsafe fn block_noise(a: *mut GBAudio, cycles: u32, phase: u32, route: u32, mix: &mut [u32]) {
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
            noise_short(a, (cycles, phase), mix, (r, noise_period, amplitude), bits);
        } else {
            let mut edge: i32 = noise_period as i32 - (*a).ch4.accum as i32;
            let mut last: u32 = 0;
            let mut end = 0u32;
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
            (*a).ch4.accum = cycles.wrapping_add(noise_period).wrapping_sub(edge as u32) as u32;
        }
    }
}

#[inline(always)]
unsafe fn noise_short(
    a: *mut GBAudio,
    (cycles, phase): (u32, u32),
    mix: &mut [u32],
    (r, noise_period, amplitude): (u32, u32, u32),
    mut bits: u32,
) {
    let n = (mix.len() - 1) as u32;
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
        bits = noise_steps(bits, acc.wrapping_div(noise_period), r & 8);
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
    (*a).ch4.lfsr = noise_steps(bits, acc.wrapping_div(noise_period), r & 8) as u16;
    (*a).ch4.accum = acc.wrapping_rem(noise_period) as u32;
}
