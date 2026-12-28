//! Optional ESP-IDF 5.4 Xtensa FreeRTOS tick sampling on the replay core.
use super::*;
extern "C" {
    static pxCurrentTCBs: [Handle; 2];
    fn esp_register_freertos_tick_hook_for_cpu(cb: unsafe extern "C" fn(), core: u32) -> i32;
}
const OFF: u32 = u32::MAX;
const CAP: usize = 64;
const EXTRA: usize = if cfg!(raster_worker) { 7 } else { 0 };
static mut BUS: (u32, u32) = (0, 0);
static N: AtomicU32 = AtomicU32::new(OFF);
static PC: [AtomicU32; CAP] = [const { AtomicU32::new(0) }; CAP];
static mut DATA: *mut u32 = null_mut();
static mut LEN: usize = 0;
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
    LEN = count.checked_mul(25 + EXTRA).unwrap();
    DATA = heap_caps_malloc(LEN.checked_mul(4).unwrap(), (1 << 10) | (1 << 2)).cast();
    assert!(!DATA.is_null());
    assert_eq!(esp_register_freertos_tick_hook_for_cpu(tick, 0), 0);
}
pub fn begin() {
    #[cfg(raster_worker)]
    unsafe {
        BUS = instruction_bus();
    }
    N.store(0, Release);
}
pub unsafe fn end(index: usize) {
    let n = N.swap(OFF, AcqRel) as usize;
    assert!(n < CAP && index == ROWS && n + EXTRA < LEN - USED);
    let row = DATA.add(USED);
    ROWS += 1;
    USED += n + 1 + EXTRA;
    row.write((n + EXTRA) as u32);
    #[cfg(raster_worker)]
    {
        let (miss, access) = instruction_bus();
        let trailer = row.add(n + 1);
        trailer.copy_from_nonoverlapping(super::super::super::ppu::raster::metrics().as_ptr(), 5);
        trailer.add(5).write(miss.wrapping_sub(BUS.0));
        trailer.add(6).write(access.wrapping_sub(BUS.1));
    }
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
        assert!(count < CAP + EXTRA && count < USED - cursor);
        cursor += count + 1;
        let mut hex = [0u8; (CAP + EXTRA) * 8 + 1];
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
    assert_eq!(cursor, USED);
    printf(b"pcs_crc=%08x\n\0".as_ptr().cast(), !crc);
    #[cfg(raster_worker)]
    printf(b"raster_words=7\n\0".as_ptr().cast());
    free(DATA.cast());
}
