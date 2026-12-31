#!/usr/bin/env nu
# Build only. Never open a serial port or write a device.
use private.nu fresh
use firmware-config.nu [require rows slices]

def compare [out: path stage: int] {
    let elf = ($out | path join ($stage | into string) out inkgb_rust.elf)
    xtensa-esp32s3-elf-nm -nSC $elf out> ($out | path join $"($stage).nm")
    for section in [.flash.text .iram0.text] {
        let file = ($out | path join $"($stage)($section)")
        xtensa-esp32s3-elf-objcopy -O binary -j $section $elf $file
        require ((^stat -c %s $file | into int) > 0) $"Empty section ($section)"
        ^cmp ($out | path join $"1($section)") $file
    }
}

def main [rom: path cart: path route: path targets: path out: path] {
    let kit = $env.FILE_PWD
    $env.REPLAY_ROWS = ($route | path expand)
    $env.DUAL_SLICES = ($targets | path expand)
    for module in [audio_advance board raster] {
        let file = ($'src/guest/($module).rs')
        ^cmp ($cart | path join $file) ($kit | path join .. $file)
    }
    let count = (rows $route | get count | into int | math sum)
    require ((slices $targets | last | into int) <= $count) 'Slice outside replay'
    fresh $out
    load-env {PC_SAMPLE: '1' RASTER: '1' CLIP_JOBS: '1' PLAYOUT: '1' AUDIO_WORKER: '0' GRAY_OVERLAP: '0'}
    for stage in 1..4 {
        $env.FLOOR_STAGE = ($stage | into string)
        nu ($kit | path join firmware.nu) $rom $cart ($out | path join $env.FLOOR_STAGE) board
        compare $out $stage
    }
    print 'All four builds passed the clock, partition size and code layout checks.'
}
