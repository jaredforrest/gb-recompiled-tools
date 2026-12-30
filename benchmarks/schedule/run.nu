#!/usr/bin/env nu
def main [] {
    let dest = $env.FILE_PWD
    cd ($dest | path join ../..)
    cargo build --release --locked --bin gbtools
    let bin = ($env.CARGO_TARGET_DIR? | default target | path join release gbtools | path expand)
    let g = 'benchmarks/geometry'
    let recent = ([fleck relay wordpc] | each {|name| $"($g)/($name).trace" })
    let delays = (seq 0 250 24000 | into string | str join ',')
    let audio = [--audio-delay-us 45000]
    ^$bin schedule ...(glob $"($g)/*.trace" | sort) out> ($dest | path join all.csv)
    ^$bin schedule --observed ...$recent out> ($dest | path join observed.csv)
    ^$bin schedule --timeline $"($g)/fleck.trace" out> ($dest | path join timeline.csv)
    for stress in [0 100 250 500 1000] {
        let cost = ($dest | path join $"cost-($stress).csv")
        ^$bin schedule --overhead-us $stress --delay-us $"($delays),16743" ...$audio ...$recent out> $cost
    }
    let phase = [--phases 256 --delay-us]
    let overhead = [--overhead-us 250]
    ^$bin schedule ...$phase '0,16743' ...$audio ...$recent out> ($dest | path join phases.csv)
    ^$bin schedule ...$phase 18000 ...$overhead ...$audio ...$recent out> ($dest | path join stress.csv)
    ^$bin schedule --delay-us $delays ...$audio ...$recent out> ($dest | path join sweep.csv)
    ^$bin schedule ...$phase 7000 ...$overhead ...$audio ...$recent out> ($dest | path join fast.csv)
    cd $dest
    node ../compile.ts
    rustc --edition 2024 dashboard.rs -o dashboard
    ./dashboard
    node check.ts
}
