#!/usr/bin/env nu
use reference.nu driver
def main [output: path reference: path seed: int = 20261227] {
    let out = ($output | path expand)
    nu ($env.FILE_PWD | path join accuracy.nu) $out
    cd $reference
    let flags = [
        -DGB_INTERNAL -DGB_DISABLE_DEBUGGER -DGB_DISABLE_CHEATS -DGB_DISABLE_CHEAT_SEARCH
        -DGB_DISABLE_REWIND -DGB_DISABLE_TIMEKEEPING '-DGB_VERSION="local"'
    ]
    let modules = [apu camera display gb joypad mbc memory printer random rumble save_state sgb sm83_cpu timing workboy]
    let files = ($modules | each {|name| $"Core/($name).c"})
    gcc -shared -fPIC -O2 -Wno-multichar ...$flags ...$files -lm -o ($out | path join libsameboy.so)
    driver $out differential [instructions sameboy ports]
    ^($out | path join differential) $seed
}
