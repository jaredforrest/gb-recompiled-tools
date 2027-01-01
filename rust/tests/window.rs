//! Differential test of DMG mode-2 batching against ordinary 456-dot advances.
//! Run as a standalone test. The platform callbacks below are not used on DMG.
#[path = "../src/guest/ppu.rs"]
mod gpu;
#[path = "../src/guest/state.rs"]
mod state;
use gpu::*;
use state::*;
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

#[path = "window/timing.rs"]
mod timing;

unsafe fn start_pass(c: *mut GBContext, pass: u32) {
    let p = (*c).ppu.cast::<GBPPU>();
    (*p).scanline = 0;
    (*p).ly = 0;
    (*p).mode = PPU_MODE_OAM;
    (*p).stat_irq_mode = 2;
    (*p).mode_cycles = 0;
    (*p).visible_mode = 0;
    (*p).stat = if cfg!(stat_check) { 0x88 } else { 0x80 };
    (*p).window_y_triggered = false;
    (*p).window_triggered = false;
    (*p).window_line = 0;
    ink_changed = [0; 5];
    match pass {
        2 => {
            *(*c).oam.add(1) ^= 7;
            *(*c).oam.add(47) ^= 64;
            *(*c).vram.add(16) ^= 123;
            video_changed(c, 16);
        }
        3 => {
            (*p).scx = (*p).scx.wrapping_add(1);
            (*p).obp0 ^= 27;
            (*p).bgp ^= 75;
        }
        4 => {
            *(*c).vram.add(0x1c00) ^= 13;
            video_changed(c, 0x1c00);
        }
        _ => {}
    }
}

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
        start_pass(&raw mut c, pass);
        for n in [1, 2, 3, 11, 32, 45, 47, 2] {
            #[cfg(not(raster))]
            let before = p.framebuffer;
            #[cfg(raster)]
            let before = *p.framebuffer.get();
            let edges = timing::advance(&raw mut c, n, (pass, scx, wx), batched);
            #[cfg(raster)]
            raster::finish();
            results.push(timing::snapshot(&p, &io, &before, &edges));
        }
    }
    strip_mem = [core::ptr::null_mut(); 12];
    track_video(core::ptr::null());
    s3_invalidate_lines();
    results
}
fn cases(modes: [(u8, u8); 3], mut run: impl FnMut(u8, u8, u8, u8)) {
    for wx in [0, 1, 6, 7, 8, 39, 166, 167] {
        for wy in [0, 1, 32, 141, 144] {
            for (lcdc, scx) in modes {
                run(wx, wy, lcdc, scx);
            }
        }
    }
}

#[test]
fn compare_window_timing() {
    let _guard = gpu::tile_tests::VIDEO.lock().unwrap();
    cases([(0xe3, 0), (0xf7, 7), (0xb1, 3)], |wx, wy, lcdc, scx| {
        // SAFETY: VIDEO serializes the global GPU scratch buffers across these replay runs.
        let run = |batch| unsafe { replay(wx, wy, lcdc, scx, batch) };
        for (i, (a, b)) in run(true).iter().zip(run(false)).enumerate() {
            if let Some(pos) = a.iter().zip(b.iter()).position(|(x, y)| x != y) {
                panic!("wx {wx} wy {wy} lcdc {lcdc:x} scx {scx} step {i} offset {pos} got {} expected {}",a[pos],b[pos])
            }
        }
    });
}

// The standalone check uses a polling consumer to exercise claim/cancel
// races independently of task notification latency on the board.
#[cfg(raster_worker)]
mod gbrt {
    pub mod app {
        pub fn notify_raster() {
            std::thread::yield_now();
        }
    }
}
#[cfg(raster_check)]
fn main() {
    use std::{
        io::Write,
        sync::atomic::{AtomicBool, Ordering},
    };
    static STOP: AtomicBool = AtomicBool::new(false);
    #[cfg(raster_worker)]
    let handle = std::thread::spawn(|| {
        while !STOP.load(Ordering::Acquire) {
            // SAFETY: The single raster worker consumes only jobs published by the producer before STOP.
            unsafe { raster::consume() }
            std::hint::spin_loop();
        }
    });
    let mut out = std::io::stdout().lock();
    let modes = if cfg!(halt_check) {
        [(0x91, 0), (0x93, 7), (0x81, 3)]
    } else if cfg!(fetch_edges) {
        [(0x91, 0), (0x93, 7), (0x83, 3)]
    } else {
        [(0xe3, 0), (0xf7, 7), (0xb1, 3)]
    };
    cases(modes, |wx, wy, lcdc, scx| {
        for batch in [true, false] {
            // SAFETY: This process has one replay producer and finishes raster work before returning results.
            for result in unsafe { replay(wx, wy, lcdc, scx, batch) } {
                out.write_all(&result).unwrap();
            }
        }
    });
    #[cfg(raster_worker)]
    {
        STOP.store(true, Ordering::Release);
        handle.join().unwrap();
        // SAFETY: Joining the raster worker excludes changes to the counters during this read.
        let (remote, local) = unsafe { raster::totals() };
        eprintln!("raster rows remote={remote} local={local}");
        assert!(remote > 0 && local > 0);
    }
}
