use firmware-config.nu [flag require enabled slices]
def --env audio [] {
    if (enabled AUDIO_STREAM) { $env.AUDIO_WORKER = '1' }
    if (enabled AUDIO_WORKER) { require (enabled RASTER) 'Audio worker requires raster' }
    if (enabled EARLY_AUDIO) { require (enabled AUDIO_STREAM) 'Early audio requires streaming' }
    for name in [HOT_IRAM CART_PSRAM PC_SAMPLE AUDIO_WORKER AUDIO_STREAM EARLY_AUDIO GRAY_OVERLAP] {
        if (enabled $name) { flag $name }
    }
}

def --env pacing [fw: path ext: path] {
    let stage = ($env.FLOOR_STAGE? | default '')
    if $stage != '' {
        require ($stage =~ '^[1-4]$' and (enabled PLAYOUT) and ($env.DUAL_SLICES? | is-not-empty)) 'Invalid floor stage'
        flag floor_probe
        ^echo $"static mut STAGE: u32 = ($stage);" out>> route.rs
        cp ($fw | path join floor.rs) .
    }
    for file in [pack.rs display.rs startup.rs] { cp ($fw | path join $file) . }
    if (enabled PLAYOUT) {
        require (enabled RASTER) 'PLAYOUT requires raster'
        if (enabled AUDIO_WORKER) {
            require ((enabled AUDIO_STREAM) and $stage == '4') 'Unsupported audio worker stage'
        }
        for file in [clock.rs queue.rs] { cp ($fw | path join $file) . }
        let source = ($ext | path join components game_audio game_audio.c)
        if (open --raw $source) =~ '(?m)^atomic_uint played, dropped, nonzero, submitted;' { flag driver_stats }
        flag playout
        ^echo 'const VIDEO_US: i64 = 18000; const AUDIO_US: i64 = 45000;' out>> route.rs
        ^sed -i '/b"panel\\0"/,+3s/^            20,$/            19,/' startup.rs
    }
}

export def --env board [fw: path ext: path hash: string] {
    cd cart/src/guest
    for key in [FAST_PACK INTERNAL_HISTORY SHARE_ROWS] {
        ^echo $"const ($key): bool = (enabled $key);" out>> route.rs
    }
    audio
    pacing $fw $ext
    if ($env.BARRIER_FRAMES? | is-not-empty) {
        require ((enabled VIDEO_EVENTS) and ($env.FLOOR_STAGE? == '4')) 'Need stage 4 with events'
        let frames = (open --raw $env.BARRIER_FRAMES | lines | each {|x| $x | into int })
        require ($frames | any {|x| $x > 0 }) 'Empty frame selection'
        ^echo $"const BARRIER_MAP: &[u32] = &[($frames | str join ',')];" out>> route.rs
        ^echo '#[path="barriers.rs"] pub(crate) mod barriers;' out>> route.rs
        cp ($fw | path join barriers.rs) .
        flag barrier_probe
    }
    if ($env.DUAL_SLICES? | is-not-empty) {
        require ((enabled PC_SAMPLE) and (enabled RASTER)) 'Dual probes require PC_SAMPLE and RASTER'
        ^echo 'const TARGETS: &[usize] = &[' out>> route.rs
        for number in (slices $env.DUAL_SLICES) { ^echo $"($number)," out>> route.rs }
        ^echo '];' out>> route.rs
        cp ($fw | path join dual.rs) sample.rs
        flag dual_probe
    } else {
        cp ($fw | path join sample.rs) .
    }
    let bytes = ($hash | str replace --all --regex '..' '0x$0,')
    ^echo $"const EXPECTED:[u8;32]=[($bytes)];" out>> route.rs
    cd ../../..
}

export def components [ext: path rom: path] {
    mkdir components bootloader_components
    for name in [epd_fast game_audio ssd1681_fast ws154_pins] {
        cp -r ($ext | path join components $name) components/
    }
    cp -r ($ext | path join bootloader_components ink_clock) bootloader_components/
    let size = (^stat -c %s $rom | into int)
    require ($size <= 5177344 and ($size mod 4096) == 0) 'Invalid ROM partition size'
    ^printf 'gbrom,data,0x40,0x310000,0x%x,\n' $size out>> partitions.csv
}
