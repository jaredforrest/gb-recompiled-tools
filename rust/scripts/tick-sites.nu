#!/usr/bin/env nu
# Record the guest PC and display position at each clock update in a single replay slice.
use instrument.nu [prepare simulate]

def instrument [out: path slice: int] {
    cd ($out | path join cart src guest)
    ^echo 'pub static mut SITE_SLICE: u32 = 0;' out>> ../lib.rs
    ^sed -i '/fn play_slice(.*{/a\    crate::SITE_SLICE += 1;' gbrt.rs
    ^sed -i '/fn s3_tick_devices.*{/a\    log_tick(ctx, cycles);' tick.rs
    ^echo $"const SELECTED_SLICE: u32 = ($slice);" out>> tick.rs
    ^cat ($env.FILE_PWD | path join tick-site.rs.in) out>> tick.rs
}

def main [rom: path cart: path rows: path out: path slice: int] {
    if $slice < 1 { error make {msg: 'Slice must be positive'} }
    prepare $cart $rows $out
    instrument $out $slice
    simulate $rom $out '--cfg early_audio'
    ^grep -q '^SITE ' ($out | path join run run.log)
}
