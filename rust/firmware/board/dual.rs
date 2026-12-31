//! Selected-slice ESP-IDF 5.4 tick sampling. Interrupt handlers access
//! internal RAM only. Each CPU owns one lane while sampling is enabled.
use super::super::super::ppu::raster;
use super::{
    free, heap_caps_malloc, instruction_bus, null_mut, printf, vTaskDelay, AcqRel, Acquire, AtomicU32, Handle,
    Relaxed, Release, PRODUCER, TARGETS, WORKER,
};
extern "C" {
    static pxCurrentTCBs: [Handle; 2];
    fn esp_register_freertos_tick_hook_for_cpu(cb: unsafe extern "C" fn(), core: u32) -> i32;
}
#[cfg(not(floor_probe))]
const CAP: usize = 64;
#[cfg(floor_probe)]
const CAP: usize = 192;
const OFF: u32 = u32::MAX;
const BUSY: u32 = OFF - 1;
const WIDTH: usize = 11 + CAP * 2;
static LEN: [AtomicU32; 2] = [const { AtomicU32::new(OFF) }; 2];
static PCS: [[AtomicU32; CAP]; 2] = [const { [const { AtomicU32::new(0) }; CAP] }; 2];
static mut DATA: *mut u32 = null_mut();
static mut NEXT: usize = 0;
static mut SLICE: usize = 0;
static mut BASE: [u32; 8] = [0; 8];

#[inline(always)]
unsafe fn tick<const C: usize>() {
    let lane = &LEN[C];
    let n = lane.load(Relaxed);
    if n >= CAP as u32 || lane.compare_exchange(n, BUSY, Acquire, Relaxed).is_err() {
        return;
    }
    // Xtensa portasm saves the interrupted SP at TCB offset zero.
    let task = core::ptr::read_volatile(core::ptr::addr_of!(pxCurrentTCBs[C]));
    let sp = task.cast::<*const u32>().read_volatile();
    let pc = sp.add(1).read_volatile();
    let owner = if C == 0 { PRODUCER } else { WORKER };
    let tagged = pc | (u32::from(task != owner) << 31);
    PCS[C][n as usize].store(tagged, Relaxed);
    lane.store(n + 1, Release);
}

#[link_section = ".iram1.tick0"]
unsafe extern "C" fn first() {
    tick::<0>()
}
#[link_section = ".iram1.tick1"]
unsafe extern "C" fn second() {
    tick::<1>()
}

pub unsafe fn start(count: usize) {
    assert!(TARGETS.last().is_some_and(|&last| last <= count));
    DATA = heap_caps_malloc(TARGETS.len() * WIDTH * 4, (1 << 10) | (1 << 2)).cast();
    assert!(!DATA.is_null());
    assert_eq!(esp_register_freertos_tick_hook_for_cpu(first, 0), 0);
    assert_eq!(esp_register_freertos_tick_hook_for_cpu(second, 1), 0);
}
unsafe fn counters() -> [u32; 8] {
    let [a, b, c, d, e, f] = raster::counters();
    let (g, h) = instruction_bus();
    [a, b, c, d, e, f, g, h]
}
pub unsafe fn begin() {
    SLICE += 1;
    #[cfg(barrier_probe)]
    super::barriers::select(SLICE);
    if TARGETS.get(NEXT).copied() == Some(SLICE) {
        BASE = counters();
        for lane in &LEN {
            lane.store(0, Release);
        }
    }
}
pub unsafe fn end(index: usize) {
    if TARGETS.get(NEXT).copied() != Some(SLICE) {
        return;
    }
    assert!(index + 1 == SLICE);
    let row = DATA.add(NEXT * WIDTH);
    let mut pos = 11;
    for (c, lane) in LEN.iter().enumerate() {
        let n = loop {
            let n = lane.load(Acquire);
            if n != BUSY && lane.compare_exchange(n, OFF, AcqRel, Relaxed).is_ok() {
                break n;
            }
        };
        assert!(n < CAP as u32);
        row.add(9 + c).write(n);
        for pc in &PCS[c][..n as usize] {
            row.add(pos).write(pc.load(Relaxed));
            pos += 1;
        }
    }
    row.write(SLICE as u32);
    for (i, v) in counters().into_iter().enumerate() {
        row.add(i + 1).write(v.wrapping_sub(BASE[i]));
    }
    NEXT += 1;
}
pub unsafe fn export() {
    assert!(NEXT == TARGETS.len());
    let mut crc = !0u32;
    for i in 0..NEXT {
        let row = DATA.add(i * WIDTH);
        let len = 11 + row.add(9).read() + row.add(10).read();
        for chunk in core::slice::from_raw_parts(row, len as usize).chunks(16) {
            let hex = encode(chunk, &mut crc);
            printf(b"DUAL %u %s\n\0".as_ptr().cast(), i as u32, hex.as_ptr());
            vTaskDelay(5);
        }
    }
    printf(b"dual_crc=%08x\n\0".as_ptr().cast(), !crc);
    free(DATA.cast());
}

pub(super) fn encode(chunk: &[u32], crc: &mut u32) -> [u8; 129] {
    let mut hex = [0u8; 129];
    for (j, &x) in chunk.iter().enumerate() {
        for b in x.to_le_bytes() {
            *crc ^= u32::from(b);
            for _ in 0..8 {
                *crc = (*crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(*crc & 1));
            }
        }
        for k in 0..8 {
            hex[j * 8 + k] = b"0123456789abcdef"[((x >> (28 - 4 * k)) & 15) as usize];
        }
    }
    hex
}
