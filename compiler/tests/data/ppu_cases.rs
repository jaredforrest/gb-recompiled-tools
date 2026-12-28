// Exercise the real register and pixel paths with synthetic mapped memory.
pub unsafe fn check_ppu() {
    use crate::ppu::{
        ppu_cycles_until_next_event as deadline, ppu_read_register as read,
        ppu_render_scanline as render, ppu_reset, ppu_tick, ppu_write_register as write,
    };
    let mut c: GBContext = core::mem::zeroed();
    let mut p: GBPPU = core::mem::zeroed();
    let mut io = [0u8; 129];
    let mut vram = [0u8; 16384];
    let mut oam = [0u8; 160];
    let lcd = &raw mut p;
    c.ppu = lcd.cast();
    c.io = io.as_mut_ptr();
    c.vram = vram.as_mut_ptr();
    c.oam = oam.as_mut_ptr();
    c.config.model = GB_MODEL_DMG;
    let ctx = &raw mut c;
    ppu_reset(lcd, ctx);
    p.lcdc = 0x91;
    p.ly = 0;
    p.scanline = 0;
    p.scx = 0;
    p.scy = 0;
    p.bgp = 0xe4;
    vram[0] = 0xff;
    p.mode = PPU_MODE_OAM;
    p.visible_mode = 0;
    p.stat_irq_mode = 0;
    p.mode_cycles = 0;
    p.lcd_startup_phase = 0;
    for dots in [3, 1, 76] {
        assert_eq!(deadline(lcd, ctx), dots);
        ppu_tick(lcd, ctx, dots);
    }
    assert_eq!(p.mode, PPU_MODE_DRAW);
    assert_eq!(deadline(lcd, ctx), 1);
    // A palette write halfway through drawing affects only subsequent dots.
    for _ in 0..92 {
        ppu_tick(lcd, ctx, 1);
    }
    assert_eq!(p.draw_x, 80);
    write(lcd, ctx, 0xff47, 0xe8);
    for _ in 0..80 {
        ppu_tick(lcd, ctx, 1);
    }
    assert_eq!(p.mode, PPU_MODE_HBLANK);
    assert_eq!(&p.framebuffer[..80], &[1; 80]);
    assert_eq!(&p.framebuffer[80..160], &[2; 80]);
    write(lcd, ctx, 0xff40, 0);
    assert_eq!(deadline(lcd, ctx), u32::MAX);
    write(lcd, ctx, 0xff44, 42);
    assert_eq!(read(lcd, 0xff44), 0);
    c.config.model = GB_MODEL_CGB;
    for index in [0xff68, 0xff6a] {
        p.mode = PPU_MODE_HBLANK;
        p.visible_mode = 0;
        write(lcd, ctx, index, 0xbf);
        write(lcd, ctx, index + 1, 0x37);
        assert_eq!(read(lcd, index), 0xc0);
        p.mode = PPU_MODE_DRAW;
        write(lcd, ctx, index, 0xbf);
        write(lcd, ctx, index + 1, 0x55);
        assert_eq!(read(lcd, index), 0xc0);
        write(lcd, ctx, index, 63);
        assert_eq!(read(lcd, index + 1), 0x37);
        p.visible_mode = 3;
        assert_eq!(read(lcd, index + 1), 0xff);
    }
    c.config.model = GB_MODEL_DMG;
    ppu_reset(lcd, ctx);
    let old_rgb = gbrt_rgb_framebuffer_enabled;
    gbrt_rgb_framebuffer_enabled = true;
    p.ly = 0;
    p.latched_lcdc = 0xf1;
    p.latched_bgp = 0xe4;
    p.latched_obp0 = 0xe4;
    p.latched_obp1 = 0xe4;
    p.latched_wy = 0;
    p.latched_scx = 0;
    p.latched_scy = 0;
    vram[0x1c00..0x2000].fill(1);
    vram[..8].copy_from_slice(&[255, 0, 0, 0, 0, 0, 0, 0]);
    vram[16..18].copy_from_slice(&[0xaa, 0x55]);
    for wx in 0..=255u8 {
        p.latched_wx = wx;
        p.window_line = 0;
        p.window_triggered = false;
        render(lcd, ctx);
        assert_eq!(p.window_line, u8::from(wx <= 166));
        for x in 0..160 {
            let offset = x + 7;
            let expected = if offset >= wx && (offset - wx) % 2 == 1 {
                2
            } else {
                1
            };
            assert_eq!(p.framebuffer[x as usize], expected, "WX={wx} x={x}");
        }
    }
    p.latched_lcdc = 0x93;
    vram[33] = 255;
    vram[48..50].fill(255);
    oam[..8].copy_from_slice(&[16, 8, 2, 0, 16, 8, 3, 0]);
    render(lcd, ctx);
    assert_eq!(&p.framebuffer[..8], &[2; 8]);
    oam[3] = 0x80;
    render(lcd, ctx);
    assert_eq!(&p.framebuffer[..8], &[1; 8]);
    oam[3] = 0;
    oam[1] = 9;
    render(lcd, ctx);
    assert_eq!(p.framebuffer[1], 3);
    oam[1] = 8;
    vram[33] = 1;
    oam[3] = 0x20;
    render(lcd, ctx);
    assert_eq!(&p.framebuffer[..2], &[2, 3]);
    for entry in oam[..40].chunks_exact_mut(4) {
        entry.copy_from_slice(&[16, 0, 2, 0]);
    }
    oam[40..44].copy_from_slice(&[16, 8, 3, 0]);
    render(lcd, ctx);
    assert_eq!(&p.framebuffer[..8], &[1; 8]);
    // Fingerprint synthetic scanlines from the preceding runtime, including
    // both tile addressing modes, scrolling wrap, flipped 8x16 objects and
    // CGB tile attributes. Keep sprite Y dense enough to hit the OAM limit.
    let mut seed = 0xa77a_092du32;
    let mut byte = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 24) as u8
    };
    let mut results = [0u64; 2];
    for (model, result) in [GB_MODEL_DMG, GB_MODEL_CGB].into_iter().zip(&mut results) {
        c.config.model = model;
        ppu_reset(lcd, ctx);
        let mut hash = 0xcbf29ce484222325u64;
        for i in 0..2048 {
            if i % 32 == 0 {
                vram.fill_with(&mut byte);
            }
            p.ly = byte() % 144;
            p.latched_lcdc = 0x80 | (i & 127) as u8;
            p.latched_bgp = byte();
            p.latched_obp0 = byte();
            p.latched_obp1 = byte();
            p.latched_wx = byte();
            p.latched_wy = byte() % 144;
            p.latched_scx = byte();
            p.latched_scy = byte();
            p.opri = byte() & 1;
            p.window_line = byte() % 144;
            p.window_triggered = false;
            for entry in oam.chunks_exact_mut(4) {
                entry.copy_from_slice(&[p.ly + 1 + byte() % 24, byte(), byte(), byte()]);
            }
            render(lcd, ctx);
            let start = 160 * usize::from(p.ly);
            for value in p.framebuffer[start..start + 160]
                .iter()
                .copied()
                .chain([p.window_line, p.window_triggered as u8])
            {
                hash = (hash ^ u64::from(value)).wrapping_mul(0x100000001b3);
            }
        }
        *result = hash;
    }
    assert_eq!(results, [13089792632591339249, 3941195781035722320]);
    gbrt_rgb_framebuffer_enabled = old_rgb;
}
