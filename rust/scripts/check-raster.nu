#!/usr/bin/env nu
use window.nu [snapshot compare]

def features [] {
    let names = [clip_jobs line_events row_stream latched_stat stream_clock fused_lines parallel_rows]
    let enabled = ($names | where {|name| ($env | get -o ($name | str upcase)) == '1' })
    if 'fused_lines' in $enabled and 'line_events' not-in $enabled {
        error make {msg: 'FUSED_LINES requires LINE_EVENTS'}
    }
    $enabled
}

def main [] {
    cd ($env.FILE_PWD | path join ..)
    let flags = (features)
    let work = (mktemp -d)
    try {
        for draw in [normal split_draw] {
            snapshot $work immediate [$draw ...$flags]
            snapshot $work deferred [$draw ...$flags raster]
            compare $work immediate deferred
            snapshot $work parallel [$draw ...$flags raster raster_worker]
            compare $work immediate parallel
            print $draw
            print 'PASS 9600 raster snapshots matched in immediate, deferred and parallel modes'
        }
    } finally {
        rm -rf $work
    }
}
