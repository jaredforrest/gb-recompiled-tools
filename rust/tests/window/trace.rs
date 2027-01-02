use super::{gpu::*, GBContext};
pub(super) unsafe fn gbrt_log_ppu_scanline(_: *mut GBContext, _: Scanline) {
    std::process::abort()
}
pub(super) unsafe fn gbrt_log_ppu_register_write(_: *mut GBContext, _: RegisterWrite) {
    std::process::abort()
}
pub(super) unsafe fn gbrt_log_stat_irq_check(_: *mut GBContext, _: StatCheck) {
    std::process::abort()
}
pub(super) unsafe fn gbrt_log_stat_irq_request(_: *mut GBContext, _: StatRequest) {
    std::process::abort()
}
pub(super) unsafe fn gbrt_note_lcd_transition(_: *mut GBContext, _: LcdTransition) {
    std::process::abort()
}

// The standalone check uses a polling consumer to exercise claim/cancel
// races independently of task notification latency on the board.
#[cfg(raster_worker)]
pub mod app {
    pub fn notify_raster() {
        std::thread::yield_now();
    }
}
