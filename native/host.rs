#[no_mangle]
static mut g_joypad_buttons: u8 = 255;
#[no_mangle]
static mut g_joypad_dpad: u8 = 255;
#[no_mangle]
extern "C" fn game_audio_submit(_: *const i16, _: usize) {}
#[no_mangle]
extern "C" fn gbrt_port_detach(_: *mut u8) {}

// Check the exact byte masks independently of the scanner's CSV exports.
fn verify_masks() {
    let mut expected = std::fs::read("input/trace.map").unwrap();
    let arms = [0x150, 0x8200]
        .into_iter()
        .flat_map(|base| (0..8).map(move |i| base + 16 * i + if i < 4 { 2 } else { 3 }));
    for budget in [0, 3, 100] {
        for start in arms.clone().take(budget) {
            expected[start] = 3;
        }
        let actual = std::fs::read(format!("{budget}/pcs")).unwrap();
        assert!(expected == actual, "incorrect PC mask at budget {budget}");
    }
}

fn main() {
    let fixture = std::env::args().nth(1).as_deref() == Some("fixture");
    if fixture {
        verify_masks();
    }
    let rom = std::fs::read("cart.gb").unwrap();
    // SAFETY: only this thread uses the runtime. The ROM outlives both contexts.
    unsafe { gbrt::cases::run(&rom, fixture) }
}
