use super::{Random, Result, ffi::*, machine::Machine};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

// Mock only the host reservation. Firmware must enforce actual event windows.
static ALLOWANCE: AtomicU32 = AtomicU32::new(0);
static RESERVED: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
extern "C" fn gb_fuse_reserve(_: *mut GBContext, ticks: u32) -> i32 {
    if ticks >= ALLOWANCE.load(Relaxed) {
        return 0;
    }
    RESERVED.store(ticks, Relaxed);
    1
}
fn prepare(
    group: &Group,
    i: u32,
    rng: &mut Random,
    a: &mut Machine,
    b: &mut Machine,
) -> Result<()> {
    let bank = u8::try_from(group.bank).map_err(|e| e.to_string())?;
    let start = u16::try_from(group.start).map_err(|e| e.to_string())?;
    let acc = rng.sample() as u8;
    let pairs = std::array::from_fn(|_| {
        if i.is_multiple_of(3) {
            rng.sample()
        } else {
            0xc000 + (rng.sample() & 8191)
        }
    });
    let flags = (rng.sample() & 0xf0) as u8;
    a.prepare(bank, start, acc, pairs, flags);
    b.prepare(bank, start, acc, pairs, flags);
    if [a.wram, b.wram, a.hram, b.hram].iter().any(|p| p.is_null()) {
        return Err("missing RAM".into());
    }
    for (left, right, len) in [(a.wram, b.wram, 8192), (a.hram, b.hram, 127)] {
        if i.is_multiple_of(16) {
            for j in 0..len {
                let value = rng.sample() as u8;
                // SAFETY: each context owns separate writable DMG memory of this length.
                unsafe {
                    *left.add(j) = value;
                    *right.add(j) = value;
                }
            }
        }
    }
    for (left, right, len) in [(a.wram, b.wram, 8192), (a.hram, b.hram, 127)] {
        let offset = usize::from(rng.sample()) % len;
        let value = rng.sample() as u8;
        // SAFETY: offset is reduced within the fixed region bounds.
        unsafe {
            *left.add(offset) = value;
            *right.add(offset) = value;
        }
    }
    Ok(())
}
fn trial(group: &Group, i: u32, a: &mut Machine, b: &mut Machine) -> Result<bool> {
    RESERVED.store(0, Relaxed);
    let allowance = if i.is_multiple_of(7) { 0 } else { 256 };
    ALLOWANCE.store(allowance, Relaxed);
    a.single_step_mode = u8::from(i.is_multiple_of(19));
    let execute = group.execute.ok_or("missing group entry")?;
    // SAFETY: the callback was generated with these exact context bindings.
    let fused = unsafe { execute(&mut **a) } != 0;
    let reserved = RESERVED.load(Relaxed);
    if fused {
        if reserved == 0 || a.single_step_mode != 0 || allowance == 0 {
            return Err("invalid reservation".into());
        }
        // SAFETY: the generated group reserved these cycles on the live context.
        unsafe {
            gb_tick(&mut **a, reserved);
        }
        let elapsed: u32 = (0..group.length)
            .map(|_| b.step(GBExecutionMode_GB_EXECUTION_INTERPRETER))
            .sum();
        if reserved != elapsed {
            return Err("cycle mismatch".into());
        }
    } else if reserved != 0 {
        return Err("guard reserved cycles".into());
    }
    a.single_step_mode = 0;
    a.compare(b)?;
    Ok(fused)
}
pub fn run() -> std::result::Result<(), (u8, String)> {
    let mut a = Machine::create().map_err(|e| (2, e))?;
    let mut b = Machine::create().map_err(|e| (2, e))?;
    let mut rng = Random(241);
    let (mut exercised, mut done, mut declined) = (0usize, 0u64, 0u64);
    // SAFETY: bindgen reads the fixed table length from the generated group definitions.
    let table = unsafe { &groups };
    if table.is_empty() {
        return Err((2, "no groups".into()));
    }
    for (g, group) in table.iter().enumerate() {
        let before = done;
        for i in 0..1024 {
            prepare(group, i, &mut rng, &mut a, &mut b).map_err(|e| (2, e))?;
            if trial(group, i, &mut a, &mut b)
                .map_err(|e| (1, format!("group {g} trial {i}: {e}")))?
            {
                done += 1;
            } else {
                declined += 1;
            }
        }
        if done == before {
            eprintln!("no fast entries in group {g}");
        } else {
            exercised += 1;
        }
    }
    println!(
        "{exercised}/{} groups exercised, {done} fused, {declined} guarded exits",
        table.len()
    );
    if exercised != table.len() || declined == 0 {
        return Err((1, "incomplete guard coverage".into()));
    }
    Ok(())
}
