#!/usr/bin/env nu
use private.nu [fresh digest verify]

def main [rom: path rows: path training: path direct: path out: path] {
    let hash = (digest $rom)
    verify $hash $training
    verify $hash $direct
    fresh $out
    let src = ($out | path join src)
    cp -r ($training | path join src) $src
    let guest = ($src | path join guest)
    let interp = ($guest | path join interpreter.rs)
    let probe = 'crate::profile::record'
    ^grep -q $probe $interp
    ^sed -i '/crate::profile::record/d' $interp
    let hook = '/^    extra_rom(ctx, bank, pc.into()) != 0$/i\                crate::profile::record(bank as u16,pc);'
    let cart = ($guest | path join cartridge.rs)
    ^sed $hook ($direct | path join src guest cartridge.rs) out> $cart
    ^grep -q $probe $cart
    let bin = ($out | path join replay)
    rustc --edition 2021 -O ($src | path join lib.rs) -o $bin
    ^$bin $rom $rows ($out | path join dispatch.txt) ($out | path join paths.txt) out> ($out | path join host.log)
    ^cmp ($training | path join host.log) ($out | path join host.log)
}
