export def require [condition: bool reason: string] {
    if not $condition { error make {msg: $reason} }
}

export def enabled [key: string] {
    let value = ($env | get -o $key | default '0')
    require ($value in ['0' '1']) $"($key) must be 0 or 1"
    $value == '1'
}

export def validate-video [] {
    if (enabled EARLY_MIX) { require (enabled AUDIO_STREAM) "EARLY_MIX requires AUDIO_STREAM" }
    if (enabled AUDIO_PREFIX) {
        require (enabled AV_COMMANDS) "AUDIO_PREFIX requires AV_COMMANDS"
        require (not (enabled PPU_WORKER)) "AUDIO_PREFIX requires the standard DMG clock"
    }
    if (enabled LONG_EVENTS) { require (enabled VIDEO_EVENTS) "LONG_EVENTS requires VIDEO_EVENTS" }
    if (enabled VIDEO_EVENTS) {
        require (not (enabled PPU_WINDOW)) "Use only one CPU reservation protocol"
        require (enabled AUDIO_STREAM) "VIDEO_EVENTS requires AUDIO_STREAM"
        require (enabled ROW_STREAM) "VIDEO_EVENTS requires ROW_STREAM"
        require (not (enabled PPU_WORKER)) "Use only one display clock owner"
        require (not (enabled BLANK_BUS)) "Direct LCD reads cannot overlap video events"
    }
    if (enabled DEADLINE_JOBS) { require (enabled ROW_STREAM) "DEADLINE_JOBS requires ROW_STREAM" }
    if (enabled WORKER_CLIP) { require (enabled PARALLEL_ROWS) "WORKER_CLIP requires PARALLEL_ROWS" }
    if (enabled AV_COMMANDS) { require (enabled AUDIO_STREAM) "AV_COMMANDS requires AUDIO_STREAM" }
    if (enabled EVENT_SPAN) { require (enabled IDLE_IRQ) "EVENT_SPAN requires IDLE_IRQ" }
    if (enabled LOCAL_LEVEL) { require (enabled AV_COMMANDS) "LOCAL_LEVEL requires AV_COMMANDS" }
}
