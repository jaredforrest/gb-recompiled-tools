use private.nu fresh

export def --env prepare [cart: path rows: path out: path] {
    $env.REPLAY_ROWS = ($rows | path expand)
    hide-env --ignore-errors PC_SAMPLE DUAL_SLICES FLOOR_STAGE PLAYOUT AUDIO_WORKER
    $env.RASTER = '1'
    $env.CLIP_JOBS = '1'
    fresh $out
    cp -r $cart ($out | path join cart)
}

export def simulate [rom: path out: path flags: string] {
    let before = ($env.CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS? | default '')
    $env.CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS = $"($before) ($flags)"
    nu ($env.FILE_PWD | path join run.nu) $rom ($out | path join cart) ($out | path join run)
}

export def check [out: path tag: string per_slice: int] {
    let log = (open --raw ($out | path join run run.log) | lines)
    let slices = ($log | where {str starts-with 'T '} | length)
    let actual = ($log | where {str starts-with $tag} | length)
    if $slices == 0 or $actual != ($slices * $per_slice) { error make {msg: 'Incomplete diagnostic trace'} }
}
