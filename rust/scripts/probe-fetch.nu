#!/usr/bin/env nu
# Count producer scheduling decisions in a disposable host copy.
def main [baseline: path rom: path route: path] {
    let kit = $env.FILE_PWD
    let root = ($kit | path join ..)
    let tmp = (mktemp -d)
    try {
        cp -r ($root | path join src) $kit $tmp
        for folder in [firmware compiler] { ln -s ($root | path join $folder) ($tmp | path join $folder) }
        let probe = ($tmp | path join fetch_counters)
        rustc --edition=2021 ($kit | path join fetch_counters.rs) -o $probe
        ^$probe $tmp --host
        let check = ($tmp | path join scripts check-raster-route.nu)
        let events = ($tmp | path join events)
        try {
            AUDIO_WORKER=0 nu $check $baseline $rom $route err> $events
        } catch {|err|
            print --stderr (^tail $events)
            error make {msg: $err.msg}
        }
        ^grep '^FETCH ' $events | ^sed 's/^FETCH \[//;s/\]$//;s/ //g' out> fetch.csv
    } finally { rm -rf $tmp }
}
