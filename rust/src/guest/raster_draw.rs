#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn draw(end: usize) {
    #[cfg(floor_probe)]
    if super::super::gbrt::app::stage() < 2 { DONE = end; return; }
    for i in DONE..end {
        let row = ROWS[i];
        #[cfg(parallel_rows)]
        if usize::from(row.slot) > EXTRA + CLIPS {
            paint_fetch(row);
            continue;
        }
        #[cfg(clip_jobs)]
        if usize::from(row.slot) > EXTRA {
            paint_clip(row);
            continue;
        }
        let y = row.y as usize;
        let line = (&raw const saved_lines).cast::<LineResult>().add(y);
        let key = if row.slot == 0 {
            &raw const (*line).key
        } else {
            (&raw const SPANS).cast::<super::LineKey>().add(usize::from(row.slot - 1))
        };
        let surface = Surface {
            pixels: OUTPUT,
            ly: row.y,
            scy: row.scy,
            bgp: (*key).bgp,
        };
        if row.background {
            blit_tiles(
                surface,
                (&raw const (*key).data).cast(),
                y as u32 * 160,
                u32::from((*key).scx & 7),
                160,
                u32::from(row.left),
                u32::from(row.right),
            );
        } else {
            #[cfg(worker_clip)]
            let row = resolve_clip(row, &*key);
            // The pixel-only specialization has no access to live CPU or PPU state.
            render_transfer::<false, true>(
                surface,
                ptr::null_mut(),
                ptr::null(),
                key,
                row.left.into(),
                row.right.into(),
            );
        }
    }
    DONE = end;
}

#[cfg(worker_clip)]
include!("raster_bounds.rs");
