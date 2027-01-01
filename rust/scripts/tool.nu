#!/usr/bin/env nu
def --wrapped main [...args: string] {
    let manifest = ($env.FILE_PWD | path join .. compiler Cargo.toml)
    let base = match $env.OUTLINE_RESIDENT? {
        '1' => [--features outline-resident]
        'all' => [--features outline-single]
        'jump' => [--features direct-tail]
        'registers' => [--features hot-registers]
        'expanded' => [--features expanded-chain]
        'word' => [--features word-dispatch]
        _ => { if $env.WRAM_FUSION? == '1' { [--features wram-fusion] } else { [] } }
    }
    let features = if $env.PERSIST_NATIVE? == "1" {
        [--features persistent-native]
    } else if $env.REGISTER_PATHS? == "1" {
        [--features register-paths]
    } else if $env.WHOLE_NATIVE? == "1" {
        [--features whole-native]
    } else { $base }
    cargo run --locked --offline --quiet ...$features --manifest-path $manifest -- ...$args
}
