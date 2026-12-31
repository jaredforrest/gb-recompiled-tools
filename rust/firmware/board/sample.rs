//! Optional ESP-IDF 5.4 Xtensa FreeRTOS tick sampling on the replay core.
use super::{
    free, heap_caps_malloc, null_mut, printf, vTaskDelay, AcqRel, AtomicU32, Handle, Relaxed, Release, PRODUCER,
    SLICE_COUNT,
};
extern "C" {
    static pxCurrentTCBs: [Handle; 2];
    fn esp_register_freertos_tick_hook_for_cpu(cb: unsafe extern "C" fn(), core: u32) -> i32;
}
const OFF: u32 = u32::MAX;
const CAP: usize = 64;
static N: AtomicU32 = AtomicU32::new(OFF);
static PC: [AtomicU32; CAP] = [const { AtomicU32::new(0) }; CAP];
static mut DATA: *mut u32 = null_mut();
const LEN: usize = SLICE_COUNT * 25;
const BYTES: usize = LEN * core::mem::size_of::<u32>();
static mut USED: usize = 0;
static mut ROWS: usize = 0;

#[link_section = ".iram1.tick_pc"]
unsafe extern "C" fn tick() {
    let n = N.load(Relaxed);
    if n < CAP as u32 {
        // portasm.S saves the interrupted SP at TCB offset zero on ISR entry.
        // xtensa_context.h places XT_STK_PC one word into that frame.
        let tcb = core::ptr::read_volatile(core::ptr::addr_of!(pxCurrentTCBs[0]));
        if tcb == PRODUCER {
            let sp = tcb.cast::<*const u32>().read_volatile();
            PC[n as usize].store(sp.add(1).read_volatile(), Relaxed);
            N.store(n + 1, Release);
        }
    }
}
pub unsafe fn start(count: usize) {
    // Variable rows retain the full 64-sample interrupt buffer without
    // paying its worst-case storage for every slice in a long replay.
    USED = 0;
    ROWS = 0;
    assert_eq!(count, SLICE_COUNT);
    DATA = heap_caps_malloc(BYTES, (1 << 10) | (1 << 2)).cast();
    assert!(!DATA.is_null());
    assert_eq!(esp_register_freertos_tick_hook_for_cpu(tick, 0), 0);
}
pub fn begin() {
    N.store(0, Release);
}
pub unsafe fn end(index: usize) {
    let n = N.swap(OFF, AcqRel) as usize;
    assert!(n < CAP && index == ROWS && n < LEN - USED);
    let row = DATA.add(USED);
    ROWS += 1;
    USED += n + 1;
    row.write(n as u32);
    for (i, pc) in PC[..n].iter().enumerate() {
        row.add(i + 1).write(pc.load(Relaxed));
    }
}
pub unsafe fn export() {
    let mut crc = !0u32;
    let mut cursor = 0;
    for i in 0..ROWS {
        let row = DATA.add(cursor);
        let count = row.read() as usize;
        assert!(count < CAP && count < USED - cursor);
        cursor += count + 1;
        let mut hex = [0u8; CAP * 8 + 1];
        for (j, &x) in core::slice::from_raw_parts(row, count + 1)
            .iter()
            .enumerate()
        {
            for b in x.to_le_bytes() {
                crc ^= u32::from(b);
                for _ in 0..8 {
                    crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
                }
            }
            if j > 0 {
                for k in 0..8 {
                    hex[(j - 1) * 8 + k] = b"0123456789abcdef"[((x >> (28 - 4 * k)) & 15) as usize];
                }
            }
        }
        printf(b"PCS %u %s\n\0".as_ptr().cast(), i + 1, hex.as_ptr());
        if i % 2 == 1 {
            vTaskDelay(5);
        }
    }
    assert!(cursor == USED);
    printf(b"pcs_crc=%08x\n\0".as_ptr().cast(), !crc);
    free(DATA.cast());
}
