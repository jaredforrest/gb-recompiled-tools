#!/usr/bin/env nu
def --wrapped main [...args: string] {
    let manifest = ($env.FILE_PWD | path join .. compiler Cargo.toml)
    let features = match $env.OUTLINE_RESIDENT? {
        '1' => [--features outline-resident]
        'all' => [--features outline-single]
        'jump' => [--features direct-tail]
        'expanded' => [--features expanded-chain]
        'word' => [--features word-dispatch]
        _ => { if $env.WRAM_FUSION? == '1' { [--features wram-fusion] } else { [] } }
    }
    cargo run --locked --offline --quiet ...$features --manifest-path $manifest -- ...$args
}
