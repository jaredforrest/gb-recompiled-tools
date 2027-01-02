export use video-config.nu [enabled require validate-video]

export def --env flag [name: string] {
    let before = ($env.CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS? | default '')
    $env.CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS = $"($before) --cfg ($name | str lowercase)"
}

export def --env common [board: bool] {
    if $board { flag board_firmware }
    validate-video
    if (enabled RASTER) {
        flag raster
        for key in [
            EARLY_MIX FAST_STACK AUDIO_PREFIX DIV_STAMP VIDEO_EVENTS LONG_EVENTS
            CLIP_JOBS PARALLEL_ROWS LINE_EVENTS ROW_STREAM WORKER_CLIP DEADLINE_JOBS
            LOCAL_LEVEL AV_COMMANDS
            EVENT_SPAN IDLE_IRQ BLANK_BUS LATCHED_STAT STREAM_CLOCK
        ] {
            if (enabled $key) { flag $key }
        }
        if (enabled FUSED_LINES) {
            require (enabled LINE_EVENTS) 'FUSED_LINES requires LINE_EVENTS'
            flag fused_lines
        }
        if (enabled AUDIO_LATCH) { flag audio_latch }
        if $board { flag raster_worker }
    }
    if (enabled PPU_WINDOW) {
        require (enabled PPU_WORKER) 'PPU_WINDOW requires PPU_WORKER'
        flag ppu_window
    }
    if (enabled PPU_WORKER) {
        require ((enabled AUDIO_STREAM) and (enabled RASTER)) 'PPU_WORKER requires AUDIO_STREAM and RASTER'
        flag ppu_worker
    }
}

export def rows [file: path] {
    let input = (open --raw $file | lines | where {|line| $line !~ '^\s*$' })
    let parsed = ($input | parse -r '^\{(?<count>[0-9]+),(?<mask>[0-9]+),(?<period>[0-9]+)\},?$')
    require ((($parsed | length) == ($input | length)) and ($parsed | is-not-empty)) 'Invalid replay rows'
    $parsed
}

export def slices [file: path] {
    let input = (open --raw $file | lines)
    require ($input | is-not-empty) 'Empty slice list'
    mut last = 0
    for raw in $input {
        require ($raw =~ '^[1-9][0-9]*$') 'Invalid slice number'
        let number = ($raw | into int)
        require ($number > $last) 'Slices must be strictly increasing'
        $last = $number
    }
    $input
}

export def --env simulator [rom: path expected: string] {
    if (enabled AUDIO_STREAM) { flag audio_worker; flag audio_stream }
    cp $rom main/input.gb
    require ((open --raw main/input.gb | hash sha256) == $expected) 'ROM changed during copy'
    if (enabled NATIVE_TEST) {
        ^sed -i 's/execute(ctx);/assert_eq!(super::verify_native(ctx),0);/' cart/src/guest/app.rs
    }
}
