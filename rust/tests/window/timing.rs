use super::*;

// The PPU and register arrays are also reachable via the emulated CPU.
// Keep raw pointers during ticks and take shared references only after raster completion.
pub(super) unsafe fn advance(
    c: *mut GBContext,
    n: u32,
    pass: u32,
    scx: u8,
    wx: u8,
    batched: bool,
) -> Vec<u8> {
    let p = (*c).ppu.cast::<GBPPU>();

    #[cfg(halt_check)]
    {
        let mut edges = Vec::new();
        for index in 0..n {
            let transfer = 252 + u32::from(scx & 7);
            let tail = (index + pass + u32::from(wx)) & 3;
            if (*p).mode == PPU_MODE_HBLANK {
                let skip = u32::from((*p).hblank_length) - (*p).mode_cycles;
                if batched { *(*c).io.add(15) &= !2; }
                ppu_tick(p, c, skip + transfer + tail);
            } else {
                ppu_tick(p, c, transfer + tail);
            }
            edges.extend_from_slice(&[(*p).stat, (*p).stat_irq_state as u8,
                (*p).stat_irq_mode, (*p).visible_mode, *(*c).io.add(15)]);
            // Objects can delay the edge. Finish that line normally.
            if (*p).mode == PPU_MODE_DRAW {
                ppu_tick(p, c, 456 - transfer - tail);
            }
        }
        return edges;
    }
    if cfg!(sync_edges) {
        let mut edges = Vec::new();
        sync_edges(c, n, pass, scx, wx, batched, &mut edges);
        return edges;
    }
    if cfg!(fetch_edges) {
        fetch_edges(c, n, batched);
    } else if cfg!(split_draw) {
        split_draw(c, n, batched);
    } else if batched {
        ppu_tick(p, c, n * 456)
    } else {
        for _ in 0..n {
            ppu_tick(p, c, 456)
        }
    }
    Vec::new()
}

unsafe fn sync_edges(
    c: *mut GBContext,
    n: u32,
    pass: u32,
    scx: u8,
    wx: u8,
    batched: bool,
    edges: &mut Vec<u8>,
) {
    let p = (*c).ppu.cast::<GBPPU>();
    for i in 0..n {
        // Vary CPU stops around early OAM, visible mode 3 and
        // startup, then alternate short transfers with palette writes.
        let oam = 1 + (i + pass) % 6;
        let startup = 80 + (i + u32::from(scx)) % 21;
        let width = 1 + (i + u32::from(wx)) % 17;
        let mut elapsed = 0;
        for end in [oam, startup, startup + width, startup + width + 5] {
            ppu_tick(p, c, end - elapsed);
            elapsed = end;
            edges.extend_from_slice(&[
                (*p).mode as u8,
                (*p).visible_mode,
                (*p).stat_irq_mode,
                (*p).stat,
                (*p).stat_irq_state as u8,
                *(*c).io.add(15),
                *(*c).io.add(0x41),
                *(*c).io.add(0x44),
                (*p).draw_startup,
                (*p).draw_stall,
                (*p).draw_x as u8,
            ]);
            edges.extend_from_slice(&(*p).mode_cycles.to_le_bytes());
            if batched && (end == startup || end == startup + width) {
                (*p).bgp ^= 0x1b;
            }
        }
        ppu_tick(p, c, 456 - elapsed);
    }
}

pub(super) unsafe fn snapshot(p: &GBPPU, io: &[u8], before: &[u8], edges: &[u8]) -> Vec<u8> {
    #[cfg(raster)]
    let pixels = &*p.framebuffer.get();
    #[cfg(not(raster))]
    let pixels = &p.framebuffer;
    let mut state = pixels.to_vec();
    state.extend_from_slice(io);
    state.extend_from_slice(&p.visible_sprite_indices);
    state.extend_from_slice(&p.visible_sprite_x);
    state.extend_from_slice(&p.visible_sprite_y);
    state.extend_from_slice(&[
        p.ly,
        p.scanline,
        p.window_line,
        p.window_triggered as u8,
        p.window_y_triggered as u8,
        p.window_pixel_x,
        p.window_active_line as u8,
        p.visible_sprite_count,
        p.stat,
        p.stat_irq_state as u8,
        p.mode as u8,
        p.visible_mode,
        p.stat_irq_mode,
    ]);
    for reg in [
        p.mode_cycles as u64,
        p.mode3_length as u64,
        p.hblank_length as u64,
        p.draw_x as u64,
        p.fetched_sprite_mask as u64,
        p.considered_bg_tiles,
    ] {
        state.extend_from_slice(&reg.to_le_bytes());
    }
    // Dirty masks may over-report. They must include every changed row.
    for y in 0..144 {
        let row = y * 160..(y + 1) * 160;
        if before[row.clone()] != pixels[row] {
            assert_ne!(ink_changed[y / 32] & (1 << (y % 32)), 0);
        }
    }
    state.extend_from_slice(edges);
    state
}

unsafe fn split_draw(c: *mut GBContext, n: u32, batched: bool) {
    let p = (*c).ppu.cast::<GBPPU>();
    // Split long background transfers at different fine scroll
    // offsets. Change registers after queuing and before flush.
    for i in 0..n {
        let first = if batched { 155 + i % 35 } else { 215 + i % 15 };
        ppu_tick(p, c, first);
        (*p).bgp ^= 0x1b;
        (*p).scx = (*p).scx.wrapping_add(8);
        ppu_tick(p, c, 456 - first);
        (*p).bgp ^= 0x1b;
        (*p).scx = (*p).scx.wrapping_sub(8);
    }
}

unsafe fn fetch_edges(c: *mut GBContext, n: u32, batched: bool) {
    let p = (*c).ppu.cast::<GBPPU>();
    for i in 0..n {
        // Stop at the last background pixel, or just before it.
        let first = 251 + u32::from((*p).scx & 7) - i % 2;
        ppu_tick(p, c, first);
        if batched {
            (*p).bgp ^= 0x1b;
        }
        ppu_tick(p, c, 1);
        if batched {
            (*p).bgp ^= 0x1b;
        }
        ppu_tick(p, c, 455 - first);
    }
}
