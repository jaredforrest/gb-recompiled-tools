// The producer snapshots both planes before VRAM can change. A run of
// 16..47 pixels cannot overlap a sprite after clipping at object edges.
// Even with seven skipped pixels the snapshot needs at most seven tiles.
const CLIPS: usize = 64;
const _: () = assert!(EXTRA + CLIPS <= u8::MAX as usize);
#[derive(Clone, Copy)]
struct Clip {
    planes: [u16; 7],
    skip: u8,
    palette: u8,
}
static mut SHORT: [Clip; CLIPS] = [Clip {
    planes: [0; 7],
    skip: 0,
    palette: 0,
}; CLIPS];
static mut CLIP_LEN: usize = 0;

#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub(super) unsafe fn queue_clip(
    p: *mut super::GBPPU,
    vram: *const u8,
    map: u32,
    (x, y): (u32, u32),
    count: u32,
) -> bool {
    if CLIP_LEN == CLIPS || (*p).ly >= 144 {
        return false;
    }
    let clip = (&raw mut SHORT).cast::<Clip>().add(CLIP_LEN);
    let left = u32::from((*p).draw_x);
    let skip = x & 7;
    (*clip).skip = skip as u8;
    (*clip).palette = (*p).bgp;
    for i in 0..(skip + count).div_ceil(8) {
        let id = vram.add((map + (((x >> 3) + i) & 31)) as usize).read();
        let addr = super::get_tile_data_addr((*p).lcdc, id, false) - 0x8000;
        let planes = vram.add(addr as usize + 2 * (y as usize & 7));
        (*clip).planes[i as usize] = u16::from_le(planes.cast::<u16>().read_unaligned());
    }
    CLIP_LEN += 1;
    enqueue(
        Surface::live(p),
        left,
        left + count,
        true,
        (EXTRA + CLIP_LEN) as u8,
    );
    true
}

// Only the strip owner touches the quartet lookup table. Never round a
// framebuffer store outwards, even if the adjacent job is already done.
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn paint_clip(row: Row) {
    let clip = &SHORT[usize::from(row.slot) - EXTRA - 1];
    paint_planes(row, clip);
}

#[inline(always)]
unsafe fn paint_planes(row: Row, clip: &Clip) {
    let table = super::quartets(clip.palette.into());
    let mut out = OUTPUT.add(160 * usize::from(row.y) + usize::from(row.left));
    let mut skip = u32::from(clip.skip);
    let mut left = u32::from(row.right - row.left);
    for &bits in &clip.planes {
        let high = (bits >> 4 & 15) | (bits >> 8 & 240);
        let low = (bits & 15) | (bits >> 4 & 240);
        let mut shades = [
            (*table.add(high as usize)).shades.to_le(),
            (*table.add(low as usize)).shades.to_le(),
        ];
        let n = left.min(8 - skip);
        super::copy_tile_fragment(out, shades.as_mut_ptr().cast::<u8>().add(skip as usize), n);
        left -= n;
        if left == 0 {
            break;
        }
        out = out.add(n as usize);
        skip = 0;
    }
}
