use super::super::{gb_audio_state_size, gbrt_audio_sync, memcmp, GBContext, GBPPU};
use core::mem::size_of;

unsafe fn region<T>(a: *const T, b: *const T, size: usize, name: &str) {
    assert!(!a.is_null() && !b.is_null());
    assert_eq!(memcmp(a.cast(), b.cast(), size), 0, "{name} mismatch");
}

unsafe fn registers(c: &GBContext) -> [u16; 4] {
    [u16::from(c.af.bytes().a), c.bc.word, c.de.word, c.hl.word]
}

pub(super) unsafe fn check(a: *mut GBContext, b: *mut GBContext, trace: bool) {
    gbrt_audio_sync(a);
    gbrt_audio_sync(b);
    let (a, b) = (&*a, &*b);
    assert_eq!(registers(a), registers(b));
    macro_rules! same {
        ($($field:ident),*) => {$(assert_eq!(a.$field, b.$field, stringify!($field));)*};
    }
    same!(
        pc,
        sp,
        f_z,
        f_n,
        f_h,
        f_c,
        ime,
        ime_pending,
        rom_bank,
        div_counter,
        total_cycles,
        cycles
    );
    region(a.io, b.io, 129, "I/O");
    region(a.wram, b.wram, 8192, "WRAM");
    region(a.vram, b.vram, 8192, "VRAM");
    region(a.hram, b.hram, 127, "HRAM");
    region(a.ppu, b.ppu, size_of::<GBPPU>(), "PPU");
    region(a.apu, b.apu, gb_audio_state_size(), "APU");
    if trace {
        let [acc, bc, de, hl] = registers(a);
        println!(
            "STATE {} {} {acc} {bc} {de} {hl} {} {} {} {} {}",
            a.pc, a.sp, a.f_z, a.f_n, a.f_h, a.f_c, a.cycles
        );
    }
}
