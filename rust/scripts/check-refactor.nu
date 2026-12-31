#!/usr/bin/env nu
# Compare two private build roots with game, board, main and alternate subtrees.
def target [name: string old: path new: path diff: path] {
    print $"Checking ($name)"
    let bin = (if $name == board { 'inkgb_rust' } else { 'gbdmg' })
    let a = ($old | path join $name out)
    let b = ($new | path join $name out)
    for file in [bootloader/bootloader.bin partition_table/partition-table.bin] {
        ^cmp ($a | path join $file) ($b | path join $file)
    }
    let elf = $"($bin).elf"
    nu ($env.FILE_PWD | path join compare-code.nu) ($a | path join $elf) ($b | path join $elf)
    ^$diff ($a | path join $elf) ($b | path join $elf)
    ^cmp ($a | path join $"($bin).bin") ($b | path join $"($bin).bin")
    ^cmp ($a | path join $elf) ($b | path join $elf)
    if $name != board { ^cmp ($old | path join $name image.bin) ($new | path join $name image.bin) }
}

def main [old: path new: path reports: path] {
    let kit = $env.FILE_PWD
    for file in [rom.sha256 host.log sites.txt functions.txt xtensa/cart_funcs_native.S] {
        ^cmp ($old | path join game $file) ($new | path join game $file)
    }
    nu ($kit | path join audit.nu) ($old | path join board) ($new | path join board)
    let tmp = (mktemp -d)
    try {
        let diff = ($tmp | path join image-diff)
        rustc --edition 2021 ($kit | path join image-diff.rs) -o $diff
        for name in [board main alternate] { target $name $old $new $diff }
        let inputs = [board/out/inkgb_rust.elf main/run.log alternate/run.log] | each {|file|
            [($old | path join $file) ($new | path join $file)]
        } | flatten
        nu ($kit | path join compare-builds.nu) ...$inputs $reports
    } finally { rm -rf $tmp }
}
