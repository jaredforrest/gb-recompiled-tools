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
include!("alu/word_and_rotate.rs");
