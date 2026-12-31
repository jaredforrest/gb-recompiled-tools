#!/usr/bin/env nu
# Run all gates even after a code mismatch so both replay reports survive.
use private.nu fresh

def gate [dir: path name: string command: string ...args: string] {
    let run = (do { ^$command ...$args } | complete)
    let log = ($dir | path join $name)
    if $name == 'sections.txt' {
        $run.stdout + $run.stderr | save $log
    } else {
        $run.stdout | save $log
        if $run.stderr != '' { print --stderr --no-newline $run.stderr }
    }
    $run.exit_code
}

def ticks [file: path] {
    open --raw $file | lines | parse -r '^\s*T\s+(?<index>\d+)\s+(?<ticks>\d+)\s*$'
}

def replay [check: path out: path route: string pair: list<string>] {
    let summary = (gate $out $"($route).txt" $check ...$pair)
    let ranges = (gate $out $"($route).csv" $check ...$pair '--ranges')
    let equal = ((ticks $pair.0) == (ticks $pair.1))
    let report = ($out | path join $"($route)-exact.txt")
    (if $equal { '' } else { 'Tick counters differ' }) | save $report
    ^cat ($out | path join $"($route).txt")
    [$summary $ranges (if $equal { 0 } else { 1 })] | math max
}

def main [old: path new: path ...args: string] {
    if ($args | length) != 5 { error make {msg: 'Provide OLD NEW OLD_MAIN NEW_MAIN OLD_ALT NEW_ALT REPORT_DIR'} }
    let out = $args.4
    fresh $out
    let kit = $env.FILE_PWD
    let tmp = (mktemp -d)
    let compare = ($tmp | path join compare)
    let check = ($tmp | path join check)
    let result = (try {
        rustc --edition 2021 -O ($kit | path join compare-functions.rs) -o $compare
        rustc --edition 2021 ($kit | path join check.rs) -o $check
        [
            (gate $out functions.csv $compare $old $new)
            (gate $out lowering.csv $compare $old $new '--lowering')
            (gate $out sections.txt nu ($kit | path join compare-code.nu) $old $new)
            (replay $check $out main [$args.0 $args.1])
            (replay $check $out alternate [$args.2 $args.3])
        ] | math max
    } finally { rm -rf $tmp })
    exit $result
}
