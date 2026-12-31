#!/usr/bin/env nu
def main [rom: path cart: path out: path] {
    let qemu = $env.QEMU
    let kit = $env.FILE_PWD
    nu ($kit | path join firmware.nu) $rom $cart $out sim
    let tmp = (mktemp -d)
    try {
        let supervisor = ($tmp | path join supervise)
        rustc --edition 2021 ($kit | path join supervise.rs) -o $supervisor
        ^$supervisor $qemu $out
    } finally { rm -rf $tmp }
}
