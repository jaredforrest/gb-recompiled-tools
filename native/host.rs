#[no_mangle]
static mut g_joypad_buttons: u8 = 255;
#[no_mangle]
static mut g_joypad_dpad: u8 = 255;
#[no_mangle]
extern "C" fn game_audio_submit(_: *const i16, _: usize) {}
#[no_mangle]
extern "C" fn gbrt_port_detach(_: *mut u8) {}

// Check the exact byte masks independently of the scanner's CSV exports.
fn verify_masks() -> std::io::Result<()> {
    let mut expected = std::fs::read("input/trace.map")?;
    let arms = [0x150, 0x8200]
        .into_iter()
        .flat_map(|base| (0..8).map(move |i| base + 16 * i + if i < 4 { 2 } else { 3 }));
    for budget in [0, 3, 100] {
        for start in arms.clone().take(budget) {
            expected[start] = 3;
        }
        let actual = std::fs::read(format!("{budget}/pcs"))?;
        assert!(expected == actual, "incorrect PC mask at budget {budget}");
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = std::env::args().nth(1).as_deref() == Some("fixture");
    if fixture {
        verify_masks()?;
    }
    let rom = std::fs::read("cart.gb")?;
    let mut rows = Vec::new();
    for row in std::fs::read_to_string("expanded/arms.csv")?
        .lines()
        .skip(1)
    {
        let columns: Vec<u16> = row.split(',').map(str::parse).collect::<Result<_, _>>()?;
        let fields: [u16; 6] = columns
            .try_into()
            .map_err(|_| format!("unexpected arm {row}"))?;
        rows.push(fields);
    }
    let masks = if fixture {
        Some(std::fs::read("100/pcs")?)
    } else {
        None
    };
    // SAFETY: only this thread uses the runtime. The ROM outlives both contexts.
    unsafe { gbrt::cases::run(&rom, &rows, masks.as_deref()) }
    Ok(())
}
