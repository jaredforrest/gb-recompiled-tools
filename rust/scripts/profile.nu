#!/usr/bin/env nu
use private.nu [fresh digest seal attach edit]

def main [rom: path rows: path out: path] {
    let hash = (digest $rom)
    let root = ($env.FILE_PWD | path join ..)
    let templates = ($root | path join compiler src)
    let src = ($out | path join src)
    let guest = ($src | path join guest)
    fresh $out
    cp -r ($root | path join src) $out
    let cart = ($guest | path join cartridge.rs)
    let size = (ls -l $rom | first | get size | into int | into string)
    open --raw ($templates | path join cartridge.rs.in) | str replace 'ROM_BYTES' $size | save $cart
    let stub = 'unsafe extern "C" fn extra_rom(_: *mut GBContext, _: u32, _: u32) -> i32 { 0 }'
    $"#[no_mangle]\n($stub)\n" | save --append $cart
    edit ($guest | path join mod.rs) 'mod gbrt;' 'pub mod gbrt;'
    let hook = 'let pc=(*ctx).pc; if pc<32768 {crate::profile::record(gb_resolve_rom_bank(ctx,pc),pc);}'
    let marker = '// INTERPRETER_FETCH_HOOK'
    edit ($guest | path join interpreter.rs) $marker $"($hook)\n            ($marker)"
    attach $out
    open --raw ($templates | path join runner.rs.in) | save --append ($guest | path join gbrt.rs)
    cp ($templates | path join profile.rs.in) ($src | path join profile.rs)
    let entry = 'mod profile;fn main(){profile::main()}'
    $"\n($entry)\n" | save --append ($src | path join lib.rs)
    let bin = ($out | path join replay)
    rustc --edition 2021 -O ($src | path join lib.rs) -o $bin
    ^$bin $rom $rows ($out | path join sites.txt) out> ($out | path join host.log)
    seal $rom $out $hash
}
