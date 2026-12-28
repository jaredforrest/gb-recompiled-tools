// The worker may only access the first two groups while CLAIMED. The
// producer packs the remaining groups and reclaims any unclaimed offer.
const OFFER: u32 = 1;
const CLAIMED: u32 = 2;
static JOB: AtomicU32 = AtomicU32::new(0);
static mut WORKER: Handle = null_mut();
static mut PRODUCER: Handle = null_mut();
static mut TOP: (*const u32, *mut u8, [u32; 2]) = (null(), null_mut(), [0; 2]);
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
        if JOB
            .compare_exchange(OFFER, CLAIMED, Acquire, Relaxed)
            .is_ok()
        {
            let (src, dst, mask) = TOP;
            ink_rows::<FAST_PACK>(src, dst, mask.as_ptr(), 0, 2);
            JOB.store(0, Release);
            wake(PRODUCER);
        }
    }
}
unsafe fn pack(src: *const u32, dst: *mut u8, masks: &[u32; 5]) {
    if masks[..4].contains(&0)
        || masks[0].count_ones() + masks[1].count_ones() < 32
        || masks[2].count_ones() + masks[3].count_ones() < 32
    {
        ink_rows::<FAST_PACK>(src, dst, masks.as_ptr(), 0, 5);
        return;
    }
    TOP = (src, dst, [masks[0], masks[1]]);
    JOB.store(OFFER, Release);
    wake(WORKER);
    ink_rows::<FAST_PACK>(src, dst, masks.as_ptr(), 2, 5);
    if JOB.compare_exchange(OFFER, 0, AcqRel, Relaxed).is_ok() {
        ink_rows::<FAST_PACK>(src, dst, masks.as_ptr(), 0, 2);
    } else {
        loop {
            ulTaskGenericNotifyTake(0, 1, u32::MAX);
            if JOB.load(Acquire) == 0 {
                break;
            }
        }
    }
}
