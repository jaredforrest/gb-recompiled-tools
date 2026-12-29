#[cfg(test)]
#[test]
fn queued_spans_keep_live_keys_and_release_slots_at_join() {
    use super::{strip_mem, tile_tests::VIDEO, Strip};
    let _guard = VIDEO.lock().unwrap();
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
