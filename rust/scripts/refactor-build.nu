#!/usr/bin/env nu
# Build from one source revision, including revisions before the Nushell migration.
use private.nu fresh

def invoke [tree: path name: string ...args: string] {
    let script = ($tree | path join scripts $name)
    let current = $script + '.nu'
    if ($current | path exists) {
        nu $current ...$args
    } else {
        bash $script ...$args
    }
}

def main [tree: path rom: path symbols: path out: path] {
    for key in [QEMU ESP_RUST INK_DRIVERS] {
        if ($env | get -o $key | is-empty) { error make {msg: $"Set ($key)"} }
    }
    for key in [RUSTFLAGS CARGO_ENCODED_RUSTFLAGS] {
        if ($env | get -o $key | is-not-empty) { error make {msg: $"Unset global ($key) for comparison"} }
    }
    fresh $out
    hide-env --ignore-errors FUNCTION_MODE NATIVE_TEST
    $env.CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS = '-Zlocation-detail=file,column'
    let rows = ($env.FILE_PWD | path join .. compiler tests data)
    $env.REPLAY_ROWS = ($rows | path join main.inc)
    let game = ($out | path join game)
    invoke $tree standalone $rom $symbols $game $env.REPLAY_ROWS
    invoke $tree firmware $rom $game ($out | path join board) board
    invoke $tree run $rom $game ($out | path join main)
    $env.REPLAY_ROWS = ($rows | path join alternate.inc)
    invoke $tree run $rom $game ($out | path join alternate)
}
