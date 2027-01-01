#!/usr/bin/env nu
# Private cartridge training and replay verification. No flash operations.
use private.nu fresh

def compare [dir: path expected: path] {
    let log = ($dir | path join run.log)
    ^grep -q '^COMPLETE' $log
    let checkpoints = ($dir | path join checkpoints)
    open --raw $log | ^tr -d '\r' | ^grep '^R ' out> $checkpoints
    ^cmp $expected $checkpoints
}

def --wrapped main [rom: path symbols: string rows: path out: path ...extra: string] {
    if ($extra | is-not-empty) { error make {msg: 'Expected ROM CODE.sym|--auto ROWS NEW_DIR'} }
    let kit = $env.FILE_PWD
    $env.REPLAY_ROWS = ($rows | path expand)
    fresh $out
    let outline = if $env.OUTLINE_RESIDENT? == 'registers' { 'registers' } else { 'jump' }
    load-env {FUNCTION_MODE: 'resident' OUTLINE_RESIDENT: $outline WRAM_FUSION: '1'}
    hide-env --ignore-errors WRAM_PROFILE WRAM_SITES RASTER CLIP_JOBS AUDIO_WORKER PLAYOUT EARLY_MIX FAST_STACK
    let all = ($out | path join all)
    let counts = ($out | path join counts)
    let game = ($out | path join game)
    let verify = ($out | path join verify)
    let reference = ($out | path join reference)
    let expected = ($out | path join expected)
    nu ($kit | path join standalone.nu) $rom $symbols $all $env.REPLAY_ROWS
    nu ($kit | path join scalar-replay.nu) $rom $env.REPLAY_ROWS out> $reference
    ^grep '^R ' $reference out> $expected
    WRAM_SITES=1 nu ($kit | path join sim-wram.nu) $rom $all $counts
    compare $counts $expected
    $env.WRAM_PROFILE = ($counts | path join sites.txt | path expand)
    $env.WRAM_LIMIT = ($env.WRAM_LIMIT? | default '40')
    ^test -s ($env.WRAM_PROFILE + '.sha256')
    nu ($kit | path join functions.nu) $rom $all $game
    nu ($kit | path join run.nu) $rom $game $verify
    compare $verify $expected
    print $"Verified generated cartridge in ($game)"
}
