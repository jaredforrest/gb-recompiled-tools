#!/usr/bin/env nu
# Compare a completed build with scalar host execution from the same sources.
use private.nu [digest verify]

def main [rom: path build: path] {
    let kit = $env.FILE_PWD
    verify (digest $rom) ($build | path join game)
    nu ($kit | path join audit.nu) ($build | path join board)
    let tmp = (mktemp -d)
    let check = ($tmp | path join check)
    let scalar = ($tmp | path join scalar)
    try {
        rustc --edition 2021 ($kit | path join check.rs) -o $check
        for route in [main alternate] {
            let run = ($build | path join $route)
            let log = ($run | path join run.log)
            let config = ($run | path join out config sdkconfig.h)
            ^grep -qx '#define CONFIG_ESP_DEFAULT_CPU_FREQ_MHZ 40' $config
            ^$check --summary $log
            let rows = ($kit | path join .. compiler tests data $"($route).inc")
            nu ($kit | path join scalar-replay.nu) $rom $rows out> $scalar
            let expected = ($tmp | path join expected)
            let actual = ($tmp | path join actual)
            ^grep '^R ' $scalar out> $expected
            open --raw $log | ^tr -d '\r' | ^grep '^R ' out> $actual
            ^diff -u $expected $actual
            print $"($route) matches the host at all (open --raw $actual | lines | length) checkpoints"
        }
    } finally { rm -rf $tmp }
}
