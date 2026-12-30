#!/usr/bin/env nu
use window.nu [snapshot compare]

def main [control: path] {
    let source = ($control | path expand --strict | path join src)
    cd ($env.FILE_PWD | path join ..)
    let work = (mktemp -d)
    try {
        let tests = ($work | path join tests)
        mkdir $tests
        cp -r tests/window.rs tests/window $tests
        ^ln -s $source ($work | path join src)
        for mode in [normal split_draw fetch_edges sync_edges] {
            snapshot $work before [$mode] ($tests | path join window.rs)
            snapshot $work after [$mode raster raster_worker]
            compare $work before after
            print $"PASS 9600 ($mode) snapshots against control"
        }
    } finally {
        rm -rf $work
    }
}
