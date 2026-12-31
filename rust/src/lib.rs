//! Single-producer InkBoy runtime. No allocation or scheduler in the hot paths.
#![cfg_attr(target_arch = "xtensa", no_std)]
pub mod input;
pub mod video;

#[cfg(target_arch = "xtensa")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    extern "C" {
        fn abort() -> !;
    }
    // SAFETY: The target C runtime provides abort with this no-argument, non-returning ABI.
    unsafe { abort() }
}

mod guest;
pub mod replay;
