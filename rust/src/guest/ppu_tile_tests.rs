#[cfg(test)]
pub(crate) mod tile_tests {
    // Cargo can run the standalone replay and the tile tests concurrently.
    pub(crate) static VIDEO: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn fragments_preserve_neighbors_at_all_alignments() {
        let tile = DmgTileRow {
            key: 0,
            shades: [0, 3, 1, 2, 3, 2, 1, 0],
        };
        for first in 0..8 {
            for n in 1..=8 - first {
                for start in 4..8 {
                    let mut out = [255u8; 20];
                    let mut expected = out;
                    expected[start..start + n].copy_from_slice(&tile.shades[first..first + n]);
                    unsafe {
                        copy_tile_fragment(
                            out.as_mut_ptr().add(start),
                            tile.shades.as_ptr().add(first),
                            n as u32,
                        );
                    }
                    assert_eq!(out, expected);
                }
            }
        }
    }

    use super::*;
    // This module is also built in isolation by tests/window.rs. The
    // runtime test supplies the actual bus, DMA and corruption handlers.
    pub(crate) fn check_sprite_index(
        write: unsafe extern "C" fn(*mut GBContext, u16, u8),
        advance: unsafe extern "C" fn(*mut GBContext, u32),
        glitches: [unsafe extern "C" fn(*mut GBContext, u16); 2],
    ) {
        let _guard = VIDEO.lock().unwrap();
        unsafe {
            let mut oam = [0u8; 160];
            let mut ctx: GBContext = core::mem::zeroed();
            let mut ppu: GBPPU = core::mem::zeroed();
            ctx.oam = oam.as_mut_ptr();
            ctx.ppu = (&raw mut ppu).cast();
            let c = &raw mut ctx;
            tracked_video = c;
            invalidate_objects();
            index_objects(&ppu, c);
            assert!(indexed_owner == c);
            write(c, 0xfe00, 16);
            assert!(indexed_owner.is_null());
            index_objects(&ppu, c);
            assert!(line_objects.count[0] == 1 && line_objects.count[8] == 0);
            ppu.lcdc = 4;
            index_objects(&ppu, c);
            assert!(line_objects.count[8] == 1);

            // Force the contiguous and the bytewise DMA path in turn.
            let mut wram = [0u8; 8192];
            ctx.wram = wram.as_mut_ptr();
            for (bank, y) in [(1, 0), (2, 16)] {
                ctx.wram.write(y);
                ctx.wram_bank = bank;
                ctx.dma.active = 1;
                ctx.dma.active_source_high = 0xc0;
                ctx.dma.progress = 0;
                ctx.dma.cycles_remaining = 644;
                advance(c, 4);
                assert!(indexed_owner.is_null());
                index_objects(&ppu, c);
                assert!(line_objects.count[0] == y / 16);
            }
            ctx.dma.active = 0;
            ppu.lcdc |= 0x80;
            ppu.mode = PPU_MODE_OAM;
            for access in glitches {
                access(c, 0xfe08);
                assert!(indexed_owner.is_null());
                index_objects(&ppu, c);
            }
            tracked_video = core::ptr::null();
            invalidate_objects();
            index_objects(&ppu, c);
            ctx.oam.write_bytes(0, 160);
            index_objects(&ppu, c);
            assert!(line_objects.count[0] == 0);
            invalidate_objects();
        }
    }

    #[test]
    fn viewport_matches_every_scroll_and_alignment() {
        let mut strip = [0u32; 46];
        unsafe {
            let src = strip.as_mut_ptr().cast::<u8>();
            for i in 0..184 {
                src.add(i).write((i * 151 + i / 7) as u8);
            }
            for offset in 0..24 {
                for alignment in 0..4 {
                    let mut output = [0xa5a5a5a5u32; 42];
                    let dst = output.as_mut_ptr().cast::<u8>();
                    copy_view(dst.add(4 + alignment), src, offset);
                    for i in 0usize..168 {
                        let x = i.wrapping_sub(4 + alignment);
                        let expected = if x < 160 {
                            src.add(offset + x).read()
                        } else {
                            0xa5
                        };
                        assert_eq!(dst.add(i).read(), expected);
                    }
                }
            }
        }
    }

    #[test]
    fn strip_equality_checks_alignment_and_last_pixel_pair() {
        let a = [0u32; 11];
        let mut b = a;
        unsafe {
            let src = a.as_ptr().cast::<u16>();
            for delta in [0, 1] {
                let dst = b.as_mut_ptr().cast::<u16>().add(delta);
                for size in 1..=21 {
                    assert!(same_strip(src, dst, size));
                    for i in 0..size {
                        dst.add(i).write(0xa55a);
                        assert!(!same_strip(src, dst, size));
                        dst.add(i).write(0);
                    }
                }
            }
        }
    }

    #[test]
    fn aligned_rows_match_unaligned_byte_path() {
        let _guard = VIDEO.lock().unwrap();
        // Use identical VRAM
        // bytes at opposite alignments, including signed tiles and map wrap.
        let mut storage = [0u16; 8193];
        let base = storage.as_mut_ptr().cast::<u8>();
        unsafe {
            for offset in [0, 8193] {
                for i in 0..8192 {
                    base.add(offset + i).write((i * 137 + i / 17) as u8);
                }
            }
            band_owner = base;
            tile_band.vram = core::ptr::null();
            for lcdc in [0, 16] {
                for x in [0, 91, 248, 255] {
                    for y in 0..256 {
                        let mut a = [0u16; 21];
                        let mut b = a;
                        source_words(a.as_mut_ptr(), base, lcdc, 0x9800, x, y, 160, y % 144);
                        source_words(
                            b.as_mut_ptr(),
                            base.add(8193),
                            lcdc,
                            0x9800,
                            x,
                            y,
                            160,
                            y % 144,
                        );
                        assert_eq!(a, b);
                    }
                }
            }
            band_owner = core::ptr::null();
            tile_band.vram = core::ptr::null();
        }
    }
}
