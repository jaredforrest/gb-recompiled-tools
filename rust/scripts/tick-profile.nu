#!/usr/bin/env nu
# Count synchronization intervals on the compiled target, independent of wall time.
use instrument.nu [prepare simulate check]

def instrument [out: path] {
    cd ($out | path join cart src guest)
    ^echo 'pub static mut PROFILE: [[u32; 8]; 4] = [[0; 8]; 4];' out>> ../lib.rs
    cp ($env.FILE_PWD | path join profile_tick.rs) .
    ^echo 'include!("profile_tick.rs");' out>> tick.rs
    ^sed -i '/fn s3_tick_devices.*{/a\    profile_tick(ctx, cycles);' tick.rs
    ^sed -i '/fn play_slice(.*{/a\    crate::PROFILE=[[0;8];4];' gbrt.rs
}

def main [rom: path cart: path rows: path out: path] {
    prepare $cart $rows $out
    instrument $out
    simulate $rom $out '--cfg tick_profile --cfg early_audio'
    check $out 'TICKS ' 4
}
