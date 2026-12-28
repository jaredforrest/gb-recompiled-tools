//! LR35902 arithmetic. Flags are separate bytes until an AF stack operation.
//! The entry points borrow the CPU exclusively for one operation. They do
//! not tick devices or call back into the bus.
use super::GBContext;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Result8 {
    value: u8,
    half: bool,
    carry: bool,
}

#[inline(always)]
fn add(a: u8, b: u8, carry: u8) -> Result8 {
    let wide = u16::from(a) + u16::from(b) + u16::from(carry);
    Result8 {
        value: wide as u8,
        half: (a & 15) + (b & 15) + carry > 15,
        carry: wide > 255,
    }
}

#[inline(always)]
fn subtract(a: u8, b: u8, borrow: u8) -> Result8 {
    Result8 {
        value: a.wrapping_sub(b).wrapping_sub(borrow),
        half: (a & 15) < (b & 15) + borrow,
        carry: u16::from(a) < u16::from(b) + u16::from(borrow),
    }
}

impl GBContext {
    #[inline(always)]
    fn accumulator(&self) -> u8 {
        // The DMG register view shares storage with the 16-bit AF pair.
        self.af.bytes().a
    }
    #[inline(always)]
    fn flags(&mut self, r: Result8, negative: bool) {
        self.f_z = u8::from(r.value == 0);
        self.f_n = u8::from(negative);
        self.f_h = u8::from(r.half);
        self.f_c = u8::from(r.carry);
    }
    #[inline(always)]
    fn store(&mut self, r: Result8, negative: bool) {
        self.flags(r, negative);
        self.af.bytes_mut().a = r.value;
    }
    #[inline(always)]
    fn logic(&mut self, value: u8, half: bool) {
        self.store(
            Result8 {
                value,
                half,
                carry: false,
            },
            false,
        );
    }
    #[inline(always)]
    fn shift(&mut self, value: u8, carry: u8) -> u8 {
        self.f_z = u8::from(value == 0);
        self.f_n = 0;
        self.f_h = 0;
        self.f_c = carry;
        value
    }
}

#[no_mangle]
pub unsafe extern "C" fn gb_add8(ptr: *mut GBContext, v: u8) {
    let c = &mut *ptr;
    c.store(add(c.accumulator(), v, 0), false)
}
#[no_mangle]
pub unsafe extern "C" fn gb_adc8(ptr: *mut GBContext, v: u8) {
    let c = &mut *ptr;
    c.store(add(c.accumulator(), v, u8::from(c.f_c != 0)), false)
}
#[no_mangle]
pub unsafe extern "C" fn gb_sub8(ptr: *mut GBContext, v: u8) {
    let c = &mut *ptr;
    c.store(subtract(c.accumulator(), v, 0), true)
}
#[no_mangle]
pub unsafe extern "C" fn gb_sbc8(ptr: *mut GBContext, v: u8) {
    let c = &mut *ptr;
    c.store(subtract(c.accumulator(), v, u8::from(c.f_c != 0)), true)
}
#[no_mangle]
pub unsafe extern "C" fn gb_cp8(ptr: *mut GBContext, v: u8) {
    let c = &mut *ptr;
    c.flags(subtract(c.accumulator(), v, 0), true)
}
#[no_mangle]
pub unsafe extern "C" fn gb_and8(ptr: *mut GBContext, v: u8) {
    let c = &mut *ptr;
    c.logic(c.accumulator() & v, true)
}
#[no_mangle]
pub unsafe extern "C" fn gb_or8(ptr: *mut GBContext, v: u8) {
    let c = &mut *ptr;
    c.logic(c.accumulator() | v, false)
}
#[no_mangle]
pub unsafe extern "C" fn gb_xor8(ptr: *mut GBContext, v: u8) {
    let c = &mut *ptr;
    c.logic(c.accumulator() ^ v, false)
}
#[no_mangle]
pub unsafe extern "C" fn gb_inc8(ptr: *mut GBContext, v: u8) -> u8 {
    let c = &mut *ptr;
    c.f_h = u8::from(v & 15 == 15);
    c.f_n = 0;
    c.f_z = u8::from(v == 255);
    v.wrapping_add(1)
}
#[no_mangle]
pub unsafe extern "C" fn gb_dec8(ptr: *mut GBContext, v: u8) -> u8 {
    let c = &mut *ptr;
    c.f_h = u8::from(v & 15 == 0);
    c.f_n = 1;
    c.f_z = u8::from(v == 1);
    v.wrapping_sub(1)
}
#[no_mangle]
pub unsafe extern "C" fn gb_add16(ptr: *mut GBContext, v: u16) {
    let c = &mut *ptr;
    let hl = c.hl.word;
    let (res, carry) = hl.overflowing_add(v);
    c.f_n = 0;
    c.f_h = u8::from((hl & 4095) + (v & 4095) > 4095);
    c.f_c = u8::from(carry);
    c.hl.word = res;
}
#[no_mangle]
pub unsafe extern "C" fn gb_rlc(ptr: *mut GBContext, v: u8) -> u8 {
    let c = &mut *ptr;
    c.shift(v.rotate_left(1), v >> 7)
}
#[no_mangle]
pub unsafe extern "C" fn gb_rrc(ptr: *mut GBContext, v: u8) -> u8 {
    let c = &mut *ptr;
    c.shift(v.rotate_right(1), v & 1)
}
#[no_mangle]
pub unsafe extern "C" fn gb_rl(ptr: *mut GBContext, v: u8) -> u8 {
    let c = &mut *ptr;
    c.shift(v << 1 | c.f_c, v >> 7)
}
#[no_mangle]
pub unsafe extern "C" fn gb_rr(ptr: *mut GBContext, v: u8) -> u8 {
    let c = &mut *ptr;
    c.shift(v >> 1 | c.f_c << 7, v & 1)
}
#[no_mangle]
pub unsafe extern "C" fn gb_sla(ptr: *mut GBContext, v: u8) -> u8 {
    let c = &mut *ptr;
    c.shift(v << 1, v >> 7)
}
#[no_mangle]
pub unsafe extern "C" fn gb_sra(ptr: *mut GBContext, v: u8) -> u8 {
    let c = &mut *ptr;
    c.shift((v as i8 >> 1) as u8, v & 1)
}
#[no_mangle]
pub unsafe extern "C" fn gb_srl(ptr: *mut GBContext, v: u8) -> u8 {
    let c = &mut *ptr;
    c.shift(v >> 1, v & 1)
}
#[no_mangle]
pub unsafe extern "C" fn gb_swap(ptr: *mut GBContext, v: u8) -> u8 {
    let c = &mut *ptr;
    c.shift(v.rotate_left(4), 0)
}
#[no_mangle]
pub unsafe extern "C" fn gb_bit(ptr: *mut GBContext, bit: u8, v: u8) {
    let c = &mut *ptr;
    c.f_z = u8::from(v & (1 << bit) == 0);
    c.f_n = 0;
    c.f_h = 1;
}
#[no_mangle]
pub unsafe extern "C" fn gb_rlca(ptr: *mut GBContext) {
    let c = &mut *ptr;
    c.af.bytes_mut().a = gb_rlc(c, c.accumulator());
    c.f_z = 0
}
#[no_mangle]
pub unsafe extern "C" fn gb_rla(ptr: *mut GBContext) {
    let c = &mut *ptr;
    c.af.bytes_mut().a = gb_rl(c, c.accumulator());
    c.f_z = 0
}
#[no_mangle]
pub unsafe extern "C" fn gb_rrca(ptr: *mut GBContext) {
    let c = &mut *ptr;
    c.af.bytes_mut().a = gb_rrc(c, c.accumulator());
    c.f_z = 0
}
#[no_mangle]
pub unsafe extern "C" fn gb_rra(ptr: *mut GBContext) {
    let c = &mut *ptr;
    c.af.bytes_mut().a = gb_rr(c, c.accumulator());
    c.f_z = 0
}
#[no_mangle]
pub unsafe extern "C" fn gb_daa(ptr: *mut GBContext) {
    let c = &mut *ptr;
    let mut a = c.accumulator();
    let subtract = c.f_n != 0;
    let low = c.f_h != 0 || (!subtract && a & 15 > 9);
    let high = c.f_c != 0 || (!subtract && a > 0x99);
    let correction = 6 * u8::from(low) + 0x60 * u8::from(high);
    a = if subtract {
        a.wrapping_sub(correction)
    } else {
        a.wrapping_add(correction)
    };
    c.af.bytes_mut().a = a;
    c.f_z = u8::from(a == 0);
    c.f_h = 0;
    c.f_c = u8::from(high);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exhaustive_add_sub() {
        for a in 0..=255u8 {
            for b in 0..=255u8 {
                for k in 0..=1u8 {
                    for (result, wide) in [
                        (add(a, b, k), i16::from(a) + i16::from(b) + i16::from(k)),
                        (
                            subtract(a, b, k),
                            i16::from(a) - i16::from(b) - i16::from(k),
                        ),
                    ] {
                        assert_eq!(
                            result,
                            Result8 {
                                value: wide as u8,
                                half: (a ^ b ^ wide as u8) & 16 != 0,
                                carry: !(0..=255).contains(&wide)
                            }
                        );
                    }
                }
            }
        }
    }
}
