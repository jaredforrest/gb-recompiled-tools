#!/usr/bin/env nu
use window.nu [snapshot compare]

def main [] {
    cd ($env.FILE_PWD | path join ..)
    let work = (mktemp -d)
    let extras = [raster raster_worker clip_jobs parallel_rows row_stream latched_stat fused_lines]
    try {
        for suite in [normal halt_check] {
            let base = [stat_check $suite line_events]
            snapshot $work reference $base
            snapshot $work candidate [...$base ...$extras]
            compare $work reference candidate
            print $"PASS ($suite) STAT edges and 9600 snapshots"
        }
    } finally {
        rm -rf $work
    }
}
