struct Channel {
    gain: i32,
    input: i32,
    output: i32,
}

#[inline(always)]
unsafe fn output_block(a: *mut GBAudio, route: u32, mix: &[u32]) {
    let n = mix.len() as u32;
    let gl: i32 = (((*a).nr50 as i32 >> 4 & 7) + 1) * 64;
    let gr: i32 = (((*a).nr50 as i32 & 7) + 1) * 64;
    let mut il: i32 = (*a).hp_prev_in_l as i32;
    let mut ir: i32 = (*a).hp_prev_in_r as i32;
    let mut ol: i32 = (*a).hp_prev_out_l as i32;
    let mut orr: i32 = (*a).hp_prev_out_r as i32;
    let mut rate: InkRate = ink_rate;
    // Integrate the edge deltas. The right lane is biased by 128.
    // Equal routing, gains and filter histories permit one mono filter.
    if n != 0 && gl == gr && il == ir && ol == orr && route >> 4 == route & 15 {
        (il, ol, rate) = mono_block(
            a,
            mix,
            Channel {
                gain: gl,
                input: il,
                output: ol,
            },
            rate,
        );
        ir = il;
        orr = ol;
    } else {
        let left = Channel {
            gain: gl,
            input: il,
            output: ol,
        };
        let right = Channel {
            gain: gr,
            input: ir,
            output: orr,
        };
        (il, ir, ol, orr, rate) = stereo_block(a, mix, left, right, rate);
    }
    ink_rate = rate;
    samples = samples.wrapping_add(n);
    (*a).hp_prev_in_l = il as i32;
    (*a).hp_prev_in_r = ir as i32;
    (*a).hp_prev_out_l = ol as i32;
    (*a).hp_prev_out_r = orr as i32;
}

#[inline(always)]
unsafe fn mono_block(
    a: *mut GBAudio,
    mix: &[u32],
    left: Channel,
    mut rate: InkRate,
) -> (i32, i32, InkRate) {
    let (gl, mut il, mut ol) = (left.gain, left.input, left.output);
    let n = mix.len() as u32;
    let mut current: u32 = 128;
    let mut bias = ol - il + (-ol >> 8);
    let mut out = 0i16;
    // With enough room we can emit the block without a per-sample flush test.
    if rate.fill + n < 512 {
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
    (il, ol, rate)
}

#[inline(always)]
unsafe fn stereo_block(
    a: *mut GBAudio,
    mix: &[u32],
    left: Channel,
    right: Channel,
    mut rate: InkRate,
) -> (i32, i32, i32, i32, InkRate) {
    let (gl, mut il, mut ol) = (left.gain, left.input, left.output);
    let (gr, mut ir, mut orr) = (right.gain, right.input, right.output);
    let n = mix.len() as u32;
    let mut current: u32 = 128;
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
    (il, ir, ol, orr, rate)
}
