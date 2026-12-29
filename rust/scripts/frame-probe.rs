// Host-only differential check. Rotate through all three destinations,
// carrying forward stale rows as the producer does on the board.
s3_halt_cycles = 0;
let ticks = play_slice(ctx, row.keys(i));
total += u64::from(ticks);
let done = (*ctx).frame_done;
let mut rows = 0;
if done != 0 {
    crate::profile::finish_frame();
    let dirty = super::ppu::ink_changed;
    super::ppu::ink_changed = [0; 5];
    rows = dirty.into_iter().map(u32::count_ones).sum::<u32>();
    let pixels = &(*(*ctx).ppu.cast::<GBPPU>()).framebuffer;
    for pending in &mut stale {
        for (mask, bits) in pending.iter_mut().zip(dirty) {
            *mask |= bits;
        }
    }
    let masks = core::mem::take(&mut stale[back]);
    let src = pixels.as_ptr().cast::<u32>();
    assert_eq!(src.align_offset(4), 0);
    let dst = packed[back].as_mut_ptr();
    if let Some((a, b)) = crate::video::split_rows(masks) {
        crate::video::ink_rows::<true>(src, dst, a.as_ptr(), 0, 5);
        crate::video::ink_rows::<true>(src, dst, b.as_ptr(), 0, 5);
    } else {
        crate::video::ink_rows::<true>(src, dst, masks.as_ptr(), 0, 5);
    }
    crate::video::ink_rows::<false>(src, reference.as_mut_ptr(), [u32::MAX;5].as_ptr(), 0, 5);
    assert!(packed[back] == reference, "dirty packing mismatch in row {} slice {}", j+1, i+1);
    back = (back+1)%3;
}
println!("F {} {} {} {} {}", j + 1, ticks, done, s3_halt_cycles, rows);
