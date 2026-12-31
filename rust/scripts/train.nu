#!/usr/bin/env nu
use private.nu edit

def main [rom: path rows: path out: path limit: int = 16000] {
    let kit = $env.FILE_PWD
    nu ($kit | path join profile.nu) $rom $rows $out
    let src = ($out | path join src)
    $"($limit)\n" | save ($out | path join limit)
    let args = [($out | path join sites.txt) $limit ($src | path join guest cartridge.rs) ($out | path join trial.S)]
    nu ($kit | path join tool.nu) profile $rom ...$args --train
    open --raw ($kit | path join .. compiler src trial.rs.in) | save --append ($src | path join profile.rs)
    edit ($src | path join lib.rs) 'fn main(){profile::main()}' 'fn main(){profile::main();profile::report()}'
    let bin = ($out | path join trial)
    rustc --edition 2021 -O ($src | path join lib.rs) -o $bin
    let log = ($out | path join trial.log)
    ^$bin $rom $rows ($out | path join misses.txt) ($out | path join paths.txt) out> $log
    ^cmp ($out | path join host.log) $log
}
