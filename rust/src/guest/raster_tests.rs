#[cfg(test)]
#[test]
fn queued_spans_keep_live_keys_and_release_slots_at_join() {
    use super::{strip_mem, tile_tests::VIDEO, Strip};
    let _guard = VIDEO.lock().unwrap();
    // SAFETY: VIDEO guards the queue and finish drains references to the local strips before exit.
    unsafe {
        finish();
        let mut pixels = [255u8; 160 * 12];
        let mut strips: [Strip; 12] = core::mem::zeroed();
        let old = strip_mem[0];
        strip_mem[0] = strips.as_mut_ptr().cast();
        let line = (&raw mut saved_lines).cast::<LineResult>();
        let saved = line.cast::<[LineResult; EXTRA / 2]>().read();
        (*line).partial = true;
        (*line).key.bgp = 42;
        for round in 0..2 {
            pixels.fill(255);
            for j in 0..EXTRA {
                let ly = (j / 2) as u8;
                let l = (j % 2) as u32 * 80;
                let (key, slot) = span_key(ly).unwrap();
                assert_ne!(slot, 0);
                (*key).bgp = 0xe4;
                (*key).scx = 0;
                (*key).data = [if (j + round) % 2 == 0 { 255 } else { 65280 }; 22];
                enqueue(Surface { pixels: pixels.as_mut_ptr(), ly, scy: 0, bgp: 0xe4 },
                    l, l + 64, true, slot);
                if j + 1 < EXTRA {
                    (*line.add((j + 1) / 2)).partial = true;
                }
            }
            assert!(span_key(5).is_none());
            finish();
            assert_eq!((*line).key.bgp, 42);
            for (j, span) in pixels.chunks_exact(80).take(EXTRA).enumerate() {
                let shade = 1 + ((j + round) % 2) as u8;
                assert_eq!(&span[..64], &[shade; 64]);
                assert_eq!(&span[64..], &[255; 16]);
            }
        }
        line.cast::<[LineResult; EXTRA / 2]>().write(saved);
        strip_mem[0] = old;
    }
}

#[cfg(clip_jobs)]
#[test]
fn clips_freeze_vram_and_palette_at_every_alignment() {
    let _guard = super::tile_tests::VIDEO.lock().unwrap();
    // SAFETY: VIDEO excludes other submitters. Each offset leaves 8 KiB of VRAM and jobs finish here.
    unsafe {
        finish();
        let mut p: super::GBPPU = core::mem::zeroed();
        let mut mem = [0u8; 8193];
        let v = &mut mem[1..];
        let dst = (&raw mut p.framebuffer).cast::<[u8; 23040]>();
        for skip in 0..8u32 {
            for width in 16..48u32 {
                let left = (width % 8) as usize;
                (*dst).fill(255);
                p.draw_x = left as u16;
                p.lcdc = 1 | ((width as u8 & 1) << 4);
                p.bgp = (skip * 31 + width) as u8;
                for (i, byte) in v.iter_mut().enumerate() {
                    *byte = (i * 73 + width as usize) as u8;
                }
                let mut expected = [255u8; 160];
                for i in 0..width as usize {
                    let x = 248 + skip as usize + i;
                    let tile = v[0x1800 + ((x / 8) % 32)];
                    let addr = super::get_tile_data_addr(p.lcdc, tile, false) as usize - 0x8000 + 14;
                    let color = super::tile_pixel(v[addr], v[addr + 1], 7 - (x % 8) as u8);
                    expected[left + i] = (p.bgp >> (2 * color)) & 3;
                }
                assert!(queue_clip(&raw mut p, v.as_ptr(), 0x1800, (248 + skip, 7), width));
                v.fill(0);
                p.bgp = 0;
                finish();
                assert_eq!(&(&*dst)[..160], &expected);
                assert_eq!(CLIP_LEN as usize, 0);
            }
        }
    }
}

#[cfg(clip_jobs)]
#[test]
fn clip_overflow_leaves_immediate_path_and_next_frame_available() {
    let _guard = super::tile_tests::VIDEO.lock().unwrap();
    // SAFETY: The sole queue producer keeps VRAM and the destination alive through overflow and join.
    unsafe {
        finish();
        let mut p: super::GBPPU = core::mem::zeroed();
        let vram = [0u8; 8192];
        let pixels = (&raw mut p.framebuffer).cast::<[u8; 23040]>();
        p.lcdc = 0x11;
        p.bgp = 0x1b;
        for _ in 0..2 {
            (*pixels).fill(255);
            for y in 0..CLIPS {
                p.ly = y as u8;
                assert!(queue_clip(&raw mut p, vram.as_ptr(), 0x1800, (0, 0), 16));
            }
            p.ly = CLIPS as u8;
            assert!(!queue_clip(&raw mut p, vram.as_ptr(), 0x1800, (0, 0), 16));
            finish();
            for row in (&*pixels).chunks_exact(160).take(CLIPS) {
                assert_eq!(&row[..16], &[3; 16]);
                assert_eq!(&row[16..], &[255; 144]);
            }
            assert_eq!((&*pixels)[CLIPS * 160], 255);
        }
    }
}

#[cfg(parallel_rows)]
#[test]
fn fetch_jobs_freeze_vram_until_join_and_refresh_changed_pages() {
    use super::{strip_mem, tile_tests::VIDEO, Strip};
    let _guard = VIDEO.lock().unwrap();
    // SAFETY: VIDEO guards strip slot 9. Each fetch joins before the test reuses its backing memory.
    unsafe {
        finish();
        let mut p: super::GBPPU = core::mem::zeroed();
        let mut strips: [Strip; 12] = core::mem::zeroed();
        let old = strip_mem[9];
        strip_mem[9] = strips.as_mut_ptr().cast();
        let mut vram = [0u8; 8192];
        let pixels = (&raw mut p.framebuffer).cast::<[u8; 23040]>();
        p.ly = 1;
        p.scy = 255;
        p.lcdc = 0x89;
        p.bgp = 0xe4;
        vram[0x1000] = 255;
        invalidate_pages(8192);
        assert!(queue_fetch(&raw mut p, vram.as_ptr(), 255, 4, 120));
        invalidate_pages(0x1000);
        vram[0x1000] = 0;
        vram[0x1001] = 255;
        p.bgp = 0;
        assert!(!queue_fetch(&raw mut p, vram.as_ptr(), 0, 124, 36));
        finish();
        assert_eq!(&(&*pixels)[164..284], &[1; 120]);
        assert_eq!((*pixels)[163], 0);
        assert_eq!((*pixels)[284], 0);
        p.bgp = 0xe4;
        assert!(queue_fetch(&raw mut p, vram.as_ptr(), 255, 4, 120));
        finish();
        assert_eq!(&(&*pixels)[164..284], &[2; 120]);
        invalidate_pages(8192);
        strip_mem[9] = old;
    }
}
