#!/usr/bin/env nu
# Count events in a private copy, independent of wall time. Never flash it.
use instrument.nu [prepare simulate check]

def instrument [out: path] {
    cd ($out | path join cart src guest)
    ^echo 'pub static mut EVENTS: [u32; 8] = [0; 8];' out>> ../lib.rs
    ^sed -i '/let wait = gb_halt_fast_forward_cycles/a\            crate::EVENTS[0]+=1;' scheduler.rs
    ^sed -i '/fn s3_tick_devices.*{/a\    crate::EVENTS[1]+=1;' tick.rs
    ^sed -i '/fn ppu_tick.*{/a\    crate::EVENTS[2]+=1;
 /let previous_draw_x =/a\            crate::EVENTS[3]+=1;
 /if run != 0 {/a\            crate::EVENTS[4]+=1;' ppu_tick.rs
    ^sed -i '/gbrt_log_interrupt_service(/i\    crate::EVENTS[5]+=u32::from(bit==2);' interrupts.rs
    if ('scheduler/edges.rs' | path exists) {
        ^sed -i '/let bit = pending.trailing_zeros();/a\    crate::EVENTS[5]+=u32::from(bit==1);' scheduler/edges.rs
    }
    ^sed -i '/fn gb_sync.*{/a\    crate::EVENTS[6]+=1;' sync.rs
    ^sed -i '/INTERPRETER_FETCH_HOOK/i\            crate::EVENTS[7]+=1;' interpreter.rs
    ^sed -i '/fn play_slice(.*{/a\    crate::EVENTS=[0;8];' gbrt.rs
    for index in 0..7 { ^grep -Fq $"crate::EVENTS[($index)]" ...(glob '*.rs') }
}

def main [rom: path cart: path rows: path out: path] {
    prepare $cart $rows $out
    instrument $out
    simulate $rom $out '--cfg event_count'
    check $out 'EVENTS ' 1
}
