// A saved row cannot be recycled until the consumer joins. Snapshot only
// the previous X coordinates before the producer overwrites the live key.
// 255 is outside the legal half-open pixel range and never reaches blit.
const DEFERRED: u8 = 255;
static mut OLD_X: [[u8; 10]; 144] = [[0; 10]; 144];

#[inline(always)]
pub(super) unsafe fn queue_bounds(y: u8, old: &super::LineKey) -> (u32, u32) {
    let xs = &mut OLD_X[usize::from(y)];
    for (x, obj) in xs.iter_mut().zip(&old.obj[..usize::from(old.count)]) {
        *x = obj[0];
    }
    (DEFERRED.into(), old.count.into())
}

#[inline]
unsafe fn resolve_clip(mut row: Row, key: &super::LineKey) -> Row {
    if row.left == DEFERRED {
        let old = &OLD_X[usize::from(row.y)][..usize::from(row.right)];
        let new = &key.obj[..usize::from(key.count)];
        let mut lo = 168;
        let mut hi = 0;
        for x in old.iter().copied().chain(new.iter().map(|obj| obj[0])) {
            lo = lo.min(x);
            hi = hi.max(x);
        }
        (row.left, row.right) = if lo < 168 && hi != 0 {
            (lo.saturating_sub(8), hi.min(160))
        } else {
            (0, 160)
        };
    }
    row
}

// Compute only the requested tiles from the worker's frozen VRAM snapshot.
// At most seven 8-pixel words cover 47 pixels plus the fine scroll.
#[cfg(all(parallel_rows, clip_jobs))]
unsafe fn fetch_fragment(row: Row, job: Fetch, vram: *const u8, map: usize, y: usize) {
    let start = usize::from(job.scroll) + usize::from(row.left);
    let end = usize::from(job.scroll) + usize::from(row.right);
    let mut clip = Clip {
        planes: [0; 7],
        skip: (start & 7) as u8,
        palette: job.palette,
    };
    for (word, col) in clip.planes.iter_mut().zip(start / 8..end.div_ceil(8)) {
        let id = *vram.add(map + (col & 31));
        let base = usize::from(super::get_tile_data_addr(job.lcdc, id, false) - 0x8000);
        *word = u16::from_le(vram.add(base + 2 * (y & 7)).cast::<u16>().read());
    }
    paint_planes(row, &clip);
}
