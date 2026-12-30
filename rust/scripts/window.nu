# Compile a snapshot driver with each requested configuration and capture all output.
export def snapshot [directory: path name: string modes: list<string> source: path = tests/window.rs] {
    let bin = ($directory | path join driver)
    let flags = ($modes | each {|mode| [--cfg $mode]} | flatten)
    rustc --edition 2021 -O --cfg raster_check ...$flags $source -o $bin
    ^$bin out> ($directory | path join $name)
}

export def compare [directory: path baseline: string candidate: string] {
    ^cmp ($directory | path join $baseline) ($directory | path join $candidate)
}
