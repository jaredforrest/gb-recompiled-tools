#[cfg(test)]
pub(crate) mod tile_tests {
    // Cargo can run the standalone replay and the tile tests concurrently.
    pub(crate) static VIDEO: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn strip_keys_follow_changed_and_scrolled_pixels() {
        let _lock = VIDEO.lock().unwrap();
        let mut strip = Strip::blank();
        let mut pixels = [0u8; 160];
        let mut words: [u16; 21] = core::array::from_fn(|i| (2417 * i) as u16);
        // SAFETY: VIDEO excludes other strip users. Restore slot zero before dropping the local strip.
        unsafe {
            let saved = strip_mem[0];
            strip_mem[0] = (&raw mut strip).cast();
            for step in 0..96 {
                let bgp = if step < 48 { 0xe4 } else { 0x1b };
                match step % 24 {
                    0..=7 => words.rotate_left(1),
                    8..=15 => words.rotate_right(1),
                    16 => words[0] ^= 255,
                    17 => words[20] ^= 0xff00,
                    18 => words[10] ^= 0x55aa,
                    19 => words.reverse(),
                    _ => (),
                }
                let surface = Surface { pixels: pixels.as_mut_ptr(), ly: 0, scy: 0, bgp };
                let skip = step % 8;
                blit_tiles(surface, words.as_ptr(), 0, (skip as u32, 160), (0, 160));
                assert_eq!(strip.words[..21], words);
                for (i, &shade) in pixels.iter().enumerate() {
                    let x = i + skip;
                    let [lo, hi] = words[x / 8].to_le_bytes();
                    let raw = tile_pixel(lo, hi, 7 - (x % 8) as u8);
                    assert_eq!(shade, apply_palette(raw, bgp));
                }
            }
            strip_mem[0] = saved;
        }
    }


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
                    // SAFETY: first+n <= 8, start+n <= 15 and the tile and output arrays are disjoint.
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
        // SAFETY: VIDEO serializes the callbacks. OAM and WRAM point into the live local arrays.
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

    include!("ppu_view_tests.rs");
}
