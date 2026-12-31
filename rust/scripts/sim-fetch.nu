#!/usr/bin/env nu
use sim-probe.nu [prepare simulate]

def main [rom: path cart: path out: path] {
    let tmp = (mktemp -d)
    try {
        prepare $cart $tmp
        let probe = ($tmp | path join fetch_counters)
        rustc --edition=2021 ($env.FILE_PWD | path join fetch_counters.rs) -o $probe
        ^$probe $tmp
        ^sed -i '/frame += 1;/a\
            let f = super::super::ppu::FETCH; super::super::ppu::FETCH = [0;6];\
            printf(b"F %u %u %u %u %u %u\\n\\0".as_ptr().cast(),f[0],f[1],f[2],f[3],f[4],f[5]);
        ' ($tmp | path join firmware sim platform.rs)
        simulate $tmp $rom $out
    } finally { rm -rf $tmp }
}
