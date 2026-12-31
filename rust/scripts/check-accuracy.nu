#!/usr/bin/env nu
use reference.nu [setup suite]

def record [log: path] {
    let results = ($in | lines | where {|line| $line starts-with 'PASS ' })
    if ($results | is-empty) { error make {msg: 'No passing differential result'} }
    for row in $results { $"($row)\n" | save --append $log }
}

def main [dependencies: path output: path] {
    let out = ($output | path expand)
    let deps = ($dependencies | path expand --strict)
    setup $out $deps [gb-test-roms mooneye-test-suite SameBoy wla-dx]
    let build = ($out | path join build)
    let log = ($out | path join random.log)
    nu ($env.FILE_PWD | path join sameboy.nu) $build ($deps | path join SameBoy) 20261227 | record $log
    for seed in 20261228..20261234 {
        ^($build | path join differential) $seed | record $log
    }
    print (open --raw $log)
    let bin = ($build | path join suite)
    suite ($env.FILE_PWD | path join ..) suite $bin
    let args = [($build | path join runner) ($deps | path join gb-test-roms) ($deps | path join mooneye-test-suite)]
    ^$bin ...$args | tee { save --raw ($out | path join roms.log) }
}
