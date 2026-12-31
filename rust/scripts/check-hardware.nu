#!/usr/bin/env nu
use reference.nu [setup driver suite]

def main [dependencies: path output: path] {
    let out = ($output | path expand)
    let deps = ($dependencies | path expand --strict)
    setup $out $deps [gb-test-roms SameBoy]
    let build = ($out | path join build)
    nu ($env.FILE_PWD | path join sameboy.nu) $build ($deps | path join SameBoy) out> ($out | path join random.log)
    driver $build hardware [hardware hardware/dma hardware/interrupts hardware/display hardware/audio]
    let bin = ($build | path join device_suite)
    suite ($env.FILE_PWD | path join ..) device_suite $bin
    ^$bin $build ($deps | path join gb-test-roms) | tee { save --raw ($out | path join summary.txt) }
}
