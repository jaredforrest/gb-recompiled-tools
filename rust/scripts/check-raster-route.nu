#!/usr/bin/env nu
# Compare every framebuffer byte, checkpoint, audio sample and dirty mask in disposable builds.
use raster/inputs.nu setup
use firmware-config.nu [enabled require validate-video]

def flags [] {
    let modes = [
        CLIP_JOBS PARALLEL_ROWS LINE_EVENTS ROW_STREAM WORKER_CLIP DEADLINE_JOBS
        LOCAL_LEVEL AV_COMMANDS EVENT_SPAN
        IDLE_IRQ BLANK_BUS LATCHED_STAT STREAM_CLOCK
        FUSED_LINES AUDIO_WORKER AUDIO_STREAM AUDIO_LATCH PPU_WORKER PPU_WINDOW EARLY_AUDIO
    ]
    if (enabled FUSED_LINES) { require (enabled LINE_EVENTS) 'FUSED_LINES requires LINE_EVENTS' }
    $env.AUDIO_WORKER = ($env.AUDIO_WORKER? | default '1')
    mut flags = [--cfg raster --cfg raster_worker]
    for name in $modes {
        if (enabled $name) { $flags = ($flags | append ['--cfg' ($name | str lowercase)]) }
    }
    $flags
}

def counters [work: path] {
    cd ($work | path join src guest)
    ^echo 'static mut FETCH_COUNTS: [u32; 3] = [0; 3];' out>> ../lib.rs
    ^echo 'static mut REMOTE_FETCHES: u32 = 0;' out>> ../lib.rs
    ^sed -i '/FETCH_LEN += 1;/a\    crate::FETCH_COUNTS[0] += 1; crate::FETCH_COUNTS[1] += count;
    /ptr::copy_nonoverlapping(vram/a\        crate::FETCH_COUNTS[2] += 1;' raster_fetch.rs
    for pair in [[end raster_stream.rs] [END raster.rs]] {
        let count = 'crate::REMOTE_FETCHES += u32::from(usize::from(ROWS[i].slot) > EXTRA + CLIPS);'
        let hook = $"/^        draw\(($pair.0)\);/i for i in DONE..($pair.0) { ($count) }"
        ^sed -i $hook $pair.1
    }
    ^sed -i '/snapshot(.*ctx,.*digest);/i\
        eprintln!("fetch row={} spans={} pixels={} pages={}",j+1,\
            {crate::FETCH_COUNTS[0]},{crate::FETCH_COUNTS[1]},{crate::FETCH_COUNTS[2]});crate::FETCH_COUNTS=[0;3];
    /task.join()/a\    eprintln!("remote fetches {}",{crate::REMOTE_FETCHES});' gbrt.rs
    ^grep -q 'REMOTE_FETCHES +=' raster.rs
}

def execute [work: path root: path rom: path rows: path threaded: bool] {
    setup $root $work (^stat -c %s $rom | into int)
    let options = (if $threaded { flags } else { [] })
    if $threaded and (enabled PARALLEL_ROWS) { counters $work }
    let test = ($work | path join test)
    let output = ($work | path join result)
    rustc --edition 2021 -Awarnings -O ...$options ($work | path join src lib.rs) -o $test
    ^$test $rom $rows ($work | path join counts) out> $output
    ^test -s $output
}

def main [baseline: path rom: path rows: path] {
    validate-video
    let tmp = (mktemp -d)
    try {
        execute ($tmp | path join baseline) ($baseline | path expand) $rom $rows false
        execute ($tmp | path join threaded) ($env.FILE_PWD | path join ..) $rom $rows true
        let result = ($tmp | path join threaded result)
        ^cmp ($tmp | path join baseline result) $result
        print $"PASS full pixel and dirty-mask and PCM stream with checkpoints (^stat -c %s $result) bytes"
    } finally { rm -rf $tmp }
}
