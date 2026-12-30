unsafe fn profile_tick(c: *mut GBContext, n: u32) {
    let bucket = match n {
        0..=4 => 0, 5..=12 => 1, 13..=24 => 2, 25..=80 => 3,
        81..=255 => 4, 256..=455 => 5, 456..=4095 => 6, _ => 7,
    };
    crate::PROFILE[0][bucket] += 1;
    crate::PROFILE[1][bucket] += n;
    let p = (*c).ppu.cast::<GBPPU>();
    if !p.is_null() {
        crate::PROFILE[2][(*p).mode as usize] += 1;
        crate::PROFILE[2][4] += u32::from(within_display_mode(p, n));
        crate::PROFILE[2][5] += u32::from((*p).stat & 0x78 == 8);
    }
    crate::PROFILE[2][6] += u32::from((*c).ime != 0);
    crate::PROFILE[2][7] += u32::from((*c).halted != 0);
    let causes = [
        s3_cpu.owner == c, (*c).dma.active != 0, (*c).serial_transfer.active != 0,
        *(*c).io.add(7) & 4 != 0, (*c).ime_pending != 0, (*c).rtc.active,
        (*c).audio_pending_cpu_cycles != 0, (*c).cycles != (*c).last_sync_cycles,
    ];
    for (i, hit) in causes.into_iter().enumerate() {
        crate::PROFILE[3][i] += u32::from(hit);
    }
}
