impl Pair {
    unsafe fn audio(&self) {
        // Known nonzero wave data distinguishes power-off clearing from startup differences.
        self.write(0xff26, 0);
        self.write(0xff26, 0x80);
        self.write(0xff1a, 0);
        for i in 0..16u8 {
            let value = 0x37 + i;
            self.step(0xe0, 0x30 + i, value);
            assert_eq!(self.read(0xff30 + u16::from(i)), (value, value));
        }
        self.step(0xe0, 0x26, 0);
        let mut lost = 0;
        for i in 0..16u8 {
            let (a, b) = self.read(0xff30 + u16::from(i));
            assert_eq!(a, 0x37 + i);
            if a != b {
                lost += 1;
            }
        }
        println!("WAVE bytes=16 different={lost}");
        for channel in 0..4 {
            self.sample_channel(channel);
        }
    }

    unsafe fn sample_channel(&self, channel: usize) {
        let mut different = 0;
        let mut checked = 0;
        let mut active = 0;
        for phase in 0..16 {
            self.write(0xff26, 0);
            self.write(0xff04, 0);
            self.write(0xff26, 0x80);
            self.idle(phase * 128);
            let base = [0x11, 0x16, 0x1b, 0x20][channel];
            if channel == 2 {
                self.step(0xe0, 0x1a, 128);
            }
            self.step(0xe0, base, 255);
            self.step(0xe0, base + 1, if channel == 2 { 0x20 } else { 0xf0 });
            self.step(0xe0, base + 3, 0xc0);
            for slot in 0..257 {
                let (a, b) = self.read(0xff26);
                active += usize::from(a & (1 << channel) != 0);
                if (a ^ b) & (1 << channel) != 0 {
                    if different == 0 {
                        println!(
                            "channel={} first mismatch phase={phase} slot={slot} ref={a:02x} actual={b:02x}",
                            channel + 1
                        );
                    }
                    different += 1;
                }
                checked += 1;
                self.idle(16);
            }
        }
        assert!(active > 0 && active < checked);
        println!(
            "APU channel={} samples={checked} different={different}",
            channel + 1
        );
    }
}
