// The worker may only access offered rows while CLAIMED. The
// producer packs the remaining groups and reclaims any unclaimed offer.
const OFFER: u32 = 1;
const CLAIMED: u32 = 2;
static JOB: AtomicU32 = AtomicU32::new(0);
static mut WORKER: Handle = null_mut();
static mut PRODUCER: Handle = null_mut();
static mut TOP: (*const u32, *mut u8, [u32; 5]) = (null(), null_mut(), [0; 5]);
extern "C" {
    fn xTaskGetCurrentTaskHandle() -> Handle;
    fn ulTaskGenericNotifyTake(index: u32, clear: i32, timeout: u32) -> u32;
    fn xTaskGenericNotify(
        task: Handle,
        index: u32,
        value: u32,
        action: i32,
        previous: *mut u32,
    ) -> i32;
}
unsafe fn wake(task: Handle) {
    assert_eq!(xTaskGenericNotify(task, 0, 0, 2, null_mut()), 1);
}
unsafe extern "C" fn pack_task(_: Handle) {
    check_clock();
    loop {
        ulTaskGenericNotifyTake(0, 1, u32::MAX);
        #[cfg(audio_worker)]
        consume_pending();
        if JOB
            .compare_exchange(OFFER, CLAIMED, Acquire, Relaxed)
            .is_ok()
        {
            let (src, dst, mask) = TOP;
            ink_rows::<FAST_PACK>(src, dst, mask.as_ptr(), 0, 5);
            JOB.store(0, Release);
            wake(PRODUCER);
        }
    }
}
unsafe fn pack(src: *const u32, dst: *mut u8, masks: &[u32; 5]) {
    let split = if SHARE_ROWS {
        crate::video::split_rows(*masks)
    } else if masks[..4].contains(&0)
        || masks[0].count_ones() + masks[1].count_ones() < 32
        || masks[2].count_ones() + masks[3].count_ones() < 32
    {
        None
    } else {
        Some((
            [masks[0], masks[1], 0, 0, 0],
            [0, 0, masks[2], masks[3], masks[4]],
        ))
    };
    let Some((worker, local)) = split else {
        ink_rows::<FAST_PACK>(src, dst, masks.as_ptr(), 0, 5);
        return;
    };
    TOP = (src, dst, worker);
    JOB.store(OFFER, Release);
    wake(WORKER);
    ink_rows::<FAST_PACK>(src, dst, local.as_ptr(), 0, 5);
    if JOB.compare_exchange(OFFER, 0, AcqRel, Relaxed).is_ok() {
        ink_rows::<FAST_PACK>(src, dst, worker.as_ptr(), 0, 5);
    } else {
        loop {
            ulTaskGenericNotifyTake(0, 1, u32::MAX);
            if JOB.load(Acquire) == 0 {
                break;
            }
        }
    }
}

// One producer and one worker. Release the mailbox only after the last
// sample has been consumed. Notifications can coalesce with a packing job,
// so both waiters always recheck their own condition.
#[cfg(audio_worker)]
mod output {
    use super::super::super::audio::{consume_mono, flush_input, CHUNK};
    use super::*;
    static LEN: AtomicU32 = AtomicU32::new(0);
    static mut PENDING: [i16; CHUNK] = [0; CHUNK];
    static mut SENT: u32 = 0;
    static mut RECEIVED: u32 = 0;
    static mut WAITS: u32 = 0;

    unsafe fn join() {
        while LEN.load(Acquire) != 0 {
            WAITS += 1;
            ulTaskGenericNotifyTake(0, 1, u32::MAX);
        }
    }
    pub(crate) unsafe fn send_mono(input: &[i16]) {
        join();
        PENDING[..input.len()].copy_from_slice(input);
        SENT += input.len() as u32;
        LEN.store(input.len() as u32, Release);
        wake(WORKER);
    }
    pub(super) unsafe fn consume_pending() {
        let n = LEN.load(Acquire);
        if n != 0 {
            consume_mono(&PENDING[..n as usize]);
            RECEIVED += n;
            LEN.store(0, Release);
            wake(PRODUCER);
        }
    }
    pub(super) unsafe fn drain() {
        flush_input();
        join();
        let received = RECEIVED;
        let sent = SENT;
        assert_eq!(sent, received);
        printf(
            b"audio_sent=%u consumed=%u waits=%u\n\0".as_ptr().cast(),
            sent,
            received,
            WAITS,
        );
    }
}
#[cfg(audio_worker)]
use output::consume_pending;
#[cfg(audio_worker)]
pub(crate) use output::send_mono;
