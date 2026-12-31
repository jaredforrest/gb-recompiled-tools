// Only the producer touches the dirty mask. Freeze the mirror from
// the first queued fetch to the join. If VRAM changes in between,
// subsequent spans use the original eager snapshots until that join.
const FETCHES: usize = 144;
const _: () = assert!(EXTRA + CLIPS + FETCHES <= u8::MAX as usize);
static mut MIRROR: [u32; 2048] = [0; 2048];
static mut DIRTY_PAGES: u32 = u32::MAX;
static mut FETCH_LEN: usize = 0;

#[derive(Clone, Copy)]
struct Fetch {
    scroll: u8,
    palette: u8,
    lcdc: u8,
}
static mut FETCH: [Fetch; FETCHES] = [Fetch {
    scroll: 0,
    palette: 0,
    lcdc: 0,
}; FETCHES];

#[inline]
pub(super) unsafe fn invalidate_pages(offset: u32) {
    if offset < 8192 {
        DIRTY_PAGES |= 1 << (offset >> 8);
    } else {
        DIRTY_PAGES = u32::MAX;
    }
}

#[inline(never)]
unsafe fn refresh_pages(vram: *const u8) {
    let dst = (&raw mut MIRROR).cast::<u8>();
    while DIRTY_PAGES != 0 {
        let offset = DIRTY_PAGES.trailing_zeros() as usize * 256;
        ptr::copy_nonoverlapping(vram.add(offset), dst.add(offset), 256);
        DIRTY_PAGES &= DIRTY_PAGES - 1;
    }
}

#[inline]
pub(super) unsafe fn queue_fetch(
    p: *mut super::GBPPU,
    vram: *const u8,
    scroll: u8,
    left: u32,
    count: u32,
) -> bool {
    if FETCH_LEN == FETCHES || (*p).ly >= 144 {
        return false;
    }
    if DIRTY_PAGES != 0 {
        if FETCH_LEN != 0 {
            return false;
        }
        refresh_pages(vram);
    }
    FETCH[FETCH_LEN] = Fetch {
        scroll,
        palette: (*p).bgp,
        lcdc: (*p).lcdc,
    };
    FETCH_LEN += 1;
    enqueue(
        Surface::live(p),
        left,
        left + count,
        true,
        (EXTRA + CLIPS + FETCH_LEN) as u8,
    );
    true
}

// The worker never touches the producer's tile-band or subscription
// tables. Partial rows have no reusable full-row signature.
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn paint_fetch(row: Row) {
    let job = FETCH[usize::from(row.slot) - EXTRA - CLIPS - 1];
    let y = usize::from(row.y.wrapping_add(row.scy));
    let vram = (&raw const MIRROR).cast::<u8>();
    let map = usize::from(super::get_bg_tilemap_addr(job.lcdc) - 0x8000) + (y >> 3) * 32;
    #[cfg(all(worker_clip, clip_jobs))]
    if row.right - row.left < 48 {
        return fetch_fragment(row, job, vram, map, y);
    }
    let column = usize::from(job.scroll >> 3);
    let mut words = [0u16; 21];
    for (i, word) in words.iter_mut().enumerate() {
        let id = *vram.add(map + ((column + i) & 31));
        let base = usize::from(super::get_tile_data_addr(job.lcdc, id, false) - 0x8000);
        *word = u16::from_le(vram.add(base + 2 * (y & 7)).cast::<u16>().read());
    }
    let surface = Surface {
        pixels: OUTPUT,
        ly: row.y,
        scy: row.scy,
        bgp: job.palette,
    };
    blit_tiles(
        surface,
        words.as_ptr(),
        u32::from(row.y) * 160,
        u32::from(job.scroll & 7),
        160,
        row.left.into(),
        row.right.into(),
    );
}
