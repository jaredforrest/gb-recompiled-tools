// One producer appends immutable row descriptors. The consumer can acquire
// another batch without a second RTOS wake or a producer-side rendezvous.
// Only finish resets the queue, after revoking OFFER or acquiring IDLE.
static HIGH_WATER: AtomicU32 = AtomicU32::new(0);

#[cfg(raster_worker)]
#[inline(always)]
unsafe fn publish_batch() {
    if LEN & 7 != 0 { return; }
    HIGH_WATER.store(LEN as u32, Release);
    if STATE.compare_exchange(0, OFFER, AcqRel, Relaxed).is_ok() {
        super::super::gbrt::app::notify_raster();
    }
}

pub(crate) unsafe fn consume() {
    if STATE.compare_exchange(OFFER, BUSY, Acquire, Relaxed).is_err() {
        return;
    }
    #[cfg(dual_probe)]
    let start = board_cycles();
    loop {
        let end = HIGH_WATER.load(Acquire) as usize;
        if end == DONE { break; }
        let count = (end - DONE) as u32;
        REMOTE += count;
        #[cfg(dual_probe)]
        SENT.fetch_add(count, Relaxed);
        draw(end);
    }
    #[cfg(dual_probe)]
    WORK.fetch_add(board_cycles().wrapping_sub(start), Relaxed);
    // A final publication racing this release is safe. The next offer
    // includes it, or finish paints the tail once the consumer has left.
    STATE.store(0, Release);
}
