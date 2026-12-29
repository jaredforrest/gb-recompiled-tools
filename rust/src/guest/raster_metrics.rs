#[cfg(dual_probe)]
static SENT: AtomicU32 = AtomicU32::new(0);
#[cfg(dual_probe)]
static WORK: AtomicU32 = AtomicU32::new(0);
#[cfg(dual_probe)]
static mut WAIT: u32 = 0;
#[cfg(dual_probe)]
static mut DRAW: u32 = 0;
#[cfg(dual_probe)]
pub(super) static mut PARTIAL: u32 = 0;
#[cfg(dual_probe)]
extern "C" { fn board_cycles() -> u32; }

// Producer snapshots never force a join or read a worker-owned mutable static.
#[cfg(dual_probe)]
pub(crate) unsafe fn counters() -> [u32; 6] {
    [SENT.load(Relaxed), LOCAL, PARTIAL, WAIT, DRAW, WORK.load(Relaxed)]
}
