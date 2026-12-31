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
fn write_length<const MAXIMUM: i32>(
    count: &mut i32,
    enabled: &mut bool,
    playing: &mut bool,
    control: u8,
    extra: bool,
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
        *count = MAXIMUM - i32::from(extra && enable);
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
        let elapsed = self.timer.wrapping_add(cycles);
        let first = self.period();
        if (elapsed as i32) < first as i32 {
            self.timer = elapsed;
            return;
        }
        // Consume the latched interval first, including any trigger delay.
        // With no register write inside this step every reload then agrees.
        let reload = oscillator_period(self.nr33, self.nr34, 2);
        self.freq = reload as u16;
        let remaining = elapsed - first;
        let extra = if remaining < reload {
            0
        } else {
            remaining / reload
        };
        self.timer = remaining - extra * reload;
        self.wave_pos = (self.wave_pos + 1 + extra as i32) & 31;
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

#[cfg(test)]
mod wave_tests {
    use super::*;

    #[test]
    fn reloads_match_individual_edges() {
        for first in [0, 2, 10, 38, 4096, 4104] {
            for freq in [0, 1, 2000, 2032, 2046, 2047] {
                for cycles in [0, 1, 2, 3, 95, 96, 383, 384, 8192] {
                    // SAFETY: Channel3 contains only scalar registers, counters, bools and a byte array.
                    let mut wave: Channel3 = unsafe { core::mem::zeroed() };
                    wave.freq = first;
                    wave.nr33 = freq as u8;
                    wave.nr34 = (freq >> 8) as u8;
                    wave.wave_pos = 31;
                    wave.timer = wave.period() - 1;
                    let mut reference = wave;
                    reference.timer += cycles;
                    while reference.timer >= reference.period() {
                        reference.timer -= reference.period();
                        reference.wave_pos = (reference.wave_pos + 1) & 31;
                        reference.freq = (2048 - freq) * 2;
                    }
                    wave.step(cycles);
                    assert_eq!(
                        (wave.freq, wave.timer, wave.wave_pos),
                        (reference.freq, reference.timer, reference.wave_pos)
                    );
                }
            }
        }
    }
}
