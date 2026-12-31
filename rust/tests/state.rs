#[path = "../src/guest/state.rs"]
mod state;
use state::*;

#[test]
fn flag_round_trip_preserves_accumulator_and_masks_low_nibble() {
    // SAFETY: Context only contains integers, pointers, booleans and optional callbacks.
    let mut cpu: GBContext = unsafe { core::mem::zeroed() };
    for word in 0..=u16::MAX {
        cpu.af.word = word;
        cpu.unpack_flags();
        let flags = word as u8;
        assert_eq!(
            [cpu.f_z, cpu.f_n, cpu.f_h, cpu.f_c],
            [128, 64, 32, 16].map(|bit| u8::from(flags & bit != 0))
        );
        cpu.pack_interpreter_flags();
        assert_eq!(cpu.af.word, word & 0xfff0);
    }
    for value in 1..=u8::MAX {
        cpu.f_z = value;
        cpu.f_n = 0;
        cpu.f_h = value;
        cpu.f_c = 0;
        cpu.pack_interpreter_flags();
        assert_eq!(cpu.af.bytes().f, 0xa0);
    }
}

#[test]
fn register_views_share_every_word_and_preserve_the_other_byte() {
    macro_rules! check {
        ($reg:ident, $hi:ident, $lo:ident) => {{
            assert_eq!(core::mem::size_of::<$reg>(), 2);
            assert_eq!(core::mem::align_of::<$reg>(), 2);
            for word in 0..=u16::MAX {
                let mut pair = $reg { word };
                let [hi, lo] = word.to_be_bytes();
                assert_eq!((pair.bytes().$hi, pair.bytes().$lo), (hi, lo));
                pair.bytes_mut().$hi = !hi;
                assert_eq!(pair.word, word ^ 0xff00);
                pair.bytes_mut().$lo = !lo;
                assert_eq!(pair.word, !word);
            }
        }};
    }
    check!(AfRegister, a, f);
    check!(BcRegister, b, c);
    check!(DeRegister, d, e);
    check!(HlRegister, h, l);
}
