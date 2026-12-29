//! Differential test of DMG mode-2 batching against ordinary 456-dot advances.
//! Run as a standalone test. The platform callbacks below are not used on DMG.
#![allow(warnings)]
#[path = "../src/guest/ppu.rs"]
mod gpu;
#[path = "../src/guest/state.rs"]
mod state;
use state::*;
use gpu::*;
#[no_mangle]
static gbrt_rgb_framebuffer_enabled: bool = false;
#[no_mangle]
unsafe extern "C" fn gbrt_hdma_hblank(_: *mut GBContext) {}
macro_rules! trace_stub {
 ($($name:ident),*) => {$(
    #[no_mangle] unsafe extern "C" fn $name() {std::process::abort()}
 )*}
}
trace_stub!(
    gbrt_log_ppu_scanline,
    gbrt_log_oam_snapshot,
    gbrt_log_stat_irq_request,
    gbrt_log_stat_irq_check
);

unsafe fn replay(wx: u8, wy: u8, lcdc: u8, scx: u8, batched: bool) -> Vec<Vec<u8>> {
    let mut c: GBContext = core::mem::zeroed();
    let mut p: GBPPU = core::mem::zeroed();
    let mut stripes: [[Strip; 12]; 12] = core::mem::zeroed();
    let mut tiles = [0u8; 8192];
    for (i, b) in tiles.iter_mut().enumerate() {
        *b = (i ^ (i >> 4) ^ (i >> 7)) as u8;
    }
    let mut oam = [0u8; 160];
    let mut io = [0u8; 129];
    for i in 0..12 {
        strip_mem[i] = stripes[i].as_mut_ptr().cast();
        oam[4 * i..4 * i + 4].copy_from_slice(&[
            16 + (i * 11) as u8,
            (i * 13) as u8,
            i as u8,
            (i * 32) as u8,
        ]);
    }
    #[cfg(fetch_edges)]
    for (i, &x) in [0, 8, 8, 10, 13, 18, 159, 166, 167, 168].iter().enumerate() {
        oam[4 * i] = 48;
        oam[4 * i + 1] = x;
    }
    c.ppu = (&raw mut p).cast();
    c.vram = tiles.as_mut_ptr();
    c.io = io.as_mut_ptr();
    c.oam = oam.as_mut_ptr();
    ppu_reset(&raw mut p, &raw const c);
    track_video(&raw const c);
    p.lcdc = lcdc;
    p.bgp = 0xe4;
    p.obp0 = 0xe4;
    p.obp1 = 0x1b;
    p.wx = wx;
    p.wy = wy;
    p.scx = scx;
    let mut results = Vec::new();
    for pass in 0..5 {
        p.scanline = 0;
        p.ly = 0;
        p.mode = PPU_MODE_OAM;
        p.stat_irq_mode = 2;
        p.mode_cycles = 0;
        p.visible_mode = 0;
        p.stat = 0x80;
        p.window_y_triggered = false;
        p.window_triggered = false;
        p.window_line = 0;
        ink_changed = [0; 5];
        match pass {
            2 => {
                oam[1] ^= 7;
                oam[47] ^= 64;
                tiles[16] ^= 123;
                video_changed(&c, 16);
            }
            3 => {
                p.scx = p.scx.wrapping_add(1);
                p.obp0 ^= 27;
                p.bgp ^= 75;
            }
            4 => {
                tiles[0x1c00] ^= 13;
                video_changed(&c, 0x1c00);
            }
            _ => {}
        }
        for n in [1, 2, 3, 11, 32, 45, 47, 2] {
            #[cfg(not(raster))]
            let before = p.framebuffer;
            #[cfg(raster)]
            let before = *p.framebuffer.get();
            let mut edges = Vec::<u8>::new();
            if cfg!(sync_edges) {
                for i in 0..n {
                    // Vary CPU stops around early OAM, visible mode 3 and
                    // startup, then alternate short transfers with palette writes.
                    let oam = 1 + (i + pass) % 6;
                    let startup = 80 + (i + u32::from(scx)) % 21;
                    let width = 1 + (i + u32::from(wx)) % 17;
                    let mut elapsed = 0;
                    for end in [oam, startup, startup + width, startup + width + 5] {
                        ppu_tick(&raw mut p, &mut c, end - elapsed);
                        elapsed = end;
                        edges.extend_from_slice(&[
                            p.mode as u8, p.visible_mode, p.stat_irq_mode, p.stat,
                            p.stat_irq_state as u8, io[15], io[0x41], io[0x44],
                            p.draw_startup, p.draw_stall, p.draw_x as u8,
                        ]);
                        edges.extend_from_slice(&p.mode_cycles.to_le_bytes());
                        if batched && (end == startup || end == startup + width) {
                            p.bgp ^= 0x1b;
                        }
                    }
                    ppu_tick(&raw mut p, &mut c, 456 - elapsed);
                }
            } else if cfg!(fetch_edges) {
                for i in 0..n {
                    // Stop at the last background pixel, or just before it.
                    let first = 251 + u32::from(p.scx & 7) - i % 2;
                    ppu_tick(&raw mut p, &mut c, first);
                    if batched { p.bgp ^= 0x1b; }
                    ppu_tick(&raw mut p, &mut c, 1);
                    if batched { p.bgp ^= 0x1b; }
                    ppu_tick(&raw mut p, &mut c, 455 - first);
                }
            } else if cfg!(split_draw) {
                // Split long background transfers at different fine scroll
                // offsets. Change registers after queuing and before flush.
                for i in 0..n {
                    let first = if batched { 155 + i % 35 } else { 215 + i % 15 };
                    ppu_tick(&raw mut p, &mut c, first);
                    p.bgp ^= 0x1b;
                    p.scx = p.scx.wrapping_add(8);
                    ppu_tick(&raw mut p, &mut c, 456-first);
                    p.bgp ^= 0x1b;
                    p.scx = p.scx.wrapping_sub(8);
                }
            } else if batched {
                ppu_tick(&raw mut p, &mut c, n * 456)
            } else {
                for _ in 0..n {
                    ppu_tick(&raw mut p, &mut c, 456)
                }
            }
            #[cfg(raster)]
            raster::finish();
            #[cfg(raster)]
            let pixels = &*p.framebuffer.get();
            #[cfg(not(raster))]
            let pixels = &p.framebuffer;
            let mut state = pixels.to_vec();
            state.extend_from_slice(&io);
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
                let row = y*160..(y+1)*160;
                if before[row.clone()] != pixels[row] {
                    assert_ne!(ink_changed[y/32] & (1 << (y%32)),0);
                }
            }
            state.extend_from_slice(&edges);
            results.push(state)
        }
    }
    strip_mem = [core::ptr::null_mut(); 12];
    track_video(core::ptr::null());
    s3_invalidate_lines();
    results
}
#[test]
fn compare_window_timing() {
    let _guard = gpu::tile_tests::VIDEO.lock().unwrap();
    for wx in [0, 1, 6, 7, 8, 39, 166, 167] {
        for wy in [0, 1, 32, 141, 144] {
            for (lcdc, scx) in [(0xe3, 0), (0xf7, 7), (0xb1, 3)] {
                let run = |batch| unsafe { replay(wx, wy, lcdc, scx, batch) };
                for (i, (a, b)) in run(true).iter().zip(run(false)).enumerate() {
                    if let Some(pos) = a.iter().zip(b.iter()).position(|(x, y)| x != y) {
                        panic!("wx {wx} wy {wy} lcdc {lcdc:x} scx {scx} step {i} offset {pos} got {} expected {}",a[pos],b[pos])
                    }
                }
            }
        }
    }
}

// The standalone check uses a polling consumer to exercise claim/cancel
// races independently of task notification latency on the board.
#[cfg(raster_worker)]
mod gbrt {
    pub mod app {
        pub fn notify_raster() { std::thread::yield_now(); }
    }
}
#[cfg(raster_check)]
fn main() {
    use std::{io::Write, sync::atomic::{AtomicBool, Ordering}};
    static STOP: AtomicBool = AtomicBool::new(false);
    #[cfg(raster_worker)]
    let handle = std::thread::spawn(|| {
        while !STOP.load(Ordering::Acquire) {
            unsafe { raster::consume() }
            std::hint::spin_loop();
        }
    });
    let mut out = std::io::stdout().lock();
    let modes = if cfg!(fetch_edges) {
        [(0x91, 0), (0x93, 7), (0x83, 3)]
    } else {
        [(0xe3, 0), (0xf7, 7), (0xb1, 3)]
    };
    for wx in [0, 1, 6, 7, 8, 39, 166, 167] {
        for wy in [0, 1, 32, 141, 144] {
            for (lcdc, scx) in modes {
                for batch in [true, false] {
                    for result in unsafe { replay(wx, wy, lcdc, scx, batch) } {
                        out.write_all(&result).unwrap();
                    }
                }
            }
        }
    }
    #[cfg(raster_worker)]
    {
        STOP.store(true,Ordering::Release);
        handle.join().unwrap();
        let (remote,local) = unsafe { raster::totals() };
        eprintln!("raster rows remote={remote} local={local}");
        assert!(remote > 0 && local > 0);
    }
}
