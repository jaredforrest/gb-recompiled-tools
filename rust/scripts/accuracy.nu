#!/usr/bin/env nu
def main [output: path] {
    let out = ($output | path expand)
    let root = ($env.FILE_PWD | path join ..)
    ^mkdir -m 700 -- $out
    ^cp -R ($root | path join src guest .) $out
    cd $out
    ^truncate -s 32768 blank.gb
    "fn 00:0000 0000\n" | save entries
    touch sites
    nu ($env.FILE_PWD | path join tool.nu) functions blank.gb entries sites cartridge.rs empty.S standard
    '#[path="cartridge.rs"] mod cartridge;' + (char nl) | save --append gbrt.rs
    let suite = ($root | path join tests accuracy)
    open --raw ($suite | path join runner.rs) | save --append gbrt.rs
    open --raw mod.rs | save fixture.rs
    open --raw ($suite | path join fixture.rs.in) | save --append fixture.rs
    rustc --edition 2021 -Awarnings -O fixture.rs -o runner
}
