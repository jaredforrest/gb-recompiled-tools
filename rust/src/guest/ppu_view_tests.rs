    #[test]
    fn viewport_matches_every_scroll_and_alignment() {
        let mut strip = [0u32; 46];
        // SAFETY: Each 160-byte copy fits the 184-byte source and 168-byte destination at these offsets.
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
    fn scroll_preserves_overlapping_rows_and_edges() {
        for right in [false, true] {
            let mut strip = Strip::blank();
            strip.words = core::array::from_fn(|i| (257 * i) as u16);
            strip.shades = core::array::from_fn(|i| i as u8);
            let mut expected = strip;
            if right {
                expected.words.copy_within(0..20, 1);
                expected.shades.copy_within(0..160, 24);
            } else {
                expected.words.copy_within(1..21, 0);
                expected.shades.copy_within(24..184, 0);
            }
            slide_tiles(&mut strip.words, right);
            slide_pixels(&mut strip, right);
            assert_eq!(strip.words, expected.words);
            assert_eq!(strip.shades, expected.shades);
            for offset in 0..=1 {
                let a = &strip.words[offset..];
                let mut b = [0u16; 21];
                b[1-offset..21-offset].copy_from_slice(&a[..20]);
                let b = &mut b[1-offset..];
                // SAFETY: Each pointer starts at a 20-word subslice, including the offset-one case.
                unsafe {
                    assert!(shifted_match(a.as_ptr(), b.as_ptr()));
                    for j in 0..20 {
                        b[j] ^= 0x8000;
                        assert!(!shifted_match(a.as_ptr(), b.as_ptr()));
                        b[j] ^= 0x8000;
                    }
                }
            }
        }
    }

    #[test]
    fn strip_equality_checks_alignment_and_last_pixel_pair() {
        let a = [0u32; 11];
        let mut b = a;
        // SAFETY: Both arrays hold 22 aligned halfwords and delta + size is at most 22.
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
        // SAFETY: VIDEO guards the band cache. Both 8192-byte regions fit the 16386-byte backing array.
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
