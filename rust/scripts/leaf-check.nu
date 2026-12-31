#!/usr/bin/env nu
use private.nu [crate digest seal attach]

def main [rom: path out: path] {
    let kit = $env.FILE_PWD
    let root = ($kit | path join ..)
    let hash = (digest $rom)
    crate $out
    $env.CARTRIDGE = ($out | path expand)
    mkdir ($out | path join xtensa)
    seal $rom $out $hash
    let manifest = ($root | path join compiler Cargo.toml)
    cargo run --offline --locked --manifest-path $manifest --example leaves -- $out
    attach $out
    ^cat ($root | path join compiler src leaf-test.rs.in) out>> ($out | path join src guest gbrt.rs)
    NATIVE_TEST=1 nu ($kit | path join run.nu) $rom $out ($out | path join sim)
    ^grep 'Checked 8960 leaf states' ($out | path join sim run.log)
}
