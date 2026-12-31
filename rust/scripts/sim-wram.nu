#!/usr/bin/env nu
use sim-probe.nu [prepare simulate]
use private.nu digest

def sites [tmp: path rom: path cart: path out: path] {
    let probe = ($tmp | path join probe)
    rustc --edition=2021 ($env.FILE_PWD | path join wram_probe.rs) -o $probe
    let count = (^$probe $tmp | into int)
    simulate $tmp $rom $out
    let output = ($out | path join sites.txt)
    let rows = (open --raw ($out | path join run.log) | lines | where {str starts-with 'H '})
    if ($rows | length) != $count { error make {msg: 'Incorrect WRAM site count'} }
    let hits = ($rows | enumerate | each {|row|
        let fields = ($row.item | split row -r '\s+')
        if $fields.1 != ($row.index | into string) or $fields.2 !~ '^[0-9]+$' {
            error make {msg: 'Invalid WRAM probe row'}
        }
        $fields.2
    })
    $hits | to text | save $output
    let input = ($cart | path join src guest cartridge.rs)
    [$rom $input $output] | each {|file| digest $file } | to text | save ($out | path join sites.txt.sha256)
}

def hits [tmp: path rom: path out: path] {
    let cart = ($tmp | path join game src guest cartridge.rs)
    ^grep -Fq 'let cell=(*ctx).wram.add(' $cart
    ^sed -i 's/let cell=(\*ctx).wram.add(/PREFIX_HITS+=1;let cell=(*ctx).wram.add(/g;
    $a pub(crate) static mut PREFIX_HITS:u32=0;' $cart
    ^sed -i '/frame += 1;/a\
            let f=super::cartridge::PREFIX_HITS;super::cartridge::PREFIX_HITS=0;\
            printf(b"F %u\\n\\0".as_ptr().cast(),f);
    ' ($tmp | path join firmware sim platform.rs)
    simulate $tmp $rom $out
    let log = (open --raw ($out | path join run.log) | lines)
    let samples = ($log | parse -r '^F (?<hits>\d+)$' | get hits)
    let frames = ($log | where {str starts-with 'T '} | length)
    if $frames == 0 or ($samples | length) != $frames { error make {msg: 'Missing WRAM hits'} }
    $samples | to text | save ($out | path join hits.txt)
}

def main [rom: path cart: path out: path] {
    let tmp = (mktemp -d)
    try {
        prepare $cart $tmp
        if $env.WRAM_SITES? == '1' {
            sites $tmp $rom $cart $out
        } else {
            hits $tmp $rom $out
        }
    } finally { rm -rf $tmp }
}
