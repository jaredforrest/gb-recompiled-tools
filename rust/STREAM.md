# Queued DMG audio and scanline events on InkBoy

The [parallel tile experiment](PARALLEL_ROWS.md) identified free time on core 1 but made the overall replay slower. These experiments use the [interrupt build](IRQ.md) as the reference, with the parallel VRAM mirror off. All use the same 40 MHz clock, DMG mode, display driver, PCM output and button replay. The objective is to reduce elapsed work and playback stalls. Idle time during pacing or panel waits is useful for battery life.

## Experiments

1. **Audio queue** replaces the one-at-a-time handoff with an eight-entry queue. Each entry represents an already elapsed DMG interval with its original DIV value. Core 0 can keep publishing while core 1 mixes earlier intervals. The publication threshold is 16,384 dots. Long HALTs can publish larger intervals. Queue capacity, register access, DIV resets and slice boundaries force synchronization. The producer reclaims unclaimed work at a barrier. Only one thread owns the APU and PCM sink at a time.
2. **Queue and scanline events** additionally advances directly from the start of a plain DMG transfer to its final dot when the current tick covers startup and all 160 pixels. It keeps partial-line reuse and dirty-mask semantics. Window-enabled lines, selected objects, tracing, short transfers and color hardware retain their existing paths. The two early OAM edges can be crossed together when only HBlank can request STAT and both edges are covered.
3. **Early audio** also publishes long reserved HALT audio before graphics catch-up. DIV and serial timing remain on the producer. This lets the worker render while core 0 processes the same guest interval. The path excludes tracing and HDMA stalls.

No replay positions or ROM addresses select these paths. Each experiment is opt-in. Physical playout with the queue is restricted to the fully instrumented output stage while the playback integration is experimental.

## Reproduction

Start in the rust directory with the toolchains, environment, trained private interrupt crate, rows and probe list from [IRQ.md](IRQ.md). Set IRQ_GAME to that crate and use a fresh private OUT. The three builds are cumulative.

```bash
set -eu
umask 077
mkdir "$OUT/stock"
git -C .. archive 47517e2 rust | tar -x --strip-components=1 -C "$OUT/stock"
cp -r "$IRQ_GAME" "$OUT/game"
dest="$OUT/game/src/guest"
cp src/guest/{mod,audio_stream,ppu_oam,ppu_line_events,tick}.rs "$dest/"
cp src/guest/deadlines/audio.rs "$dest/deadlines/"
export REPLAY_ROWS="$OUT/rows" DUAL_SLICES="$OUT/slices"
export RASTER=1 CLIP_JOBS=1 PC_SAMPLE=1 PLAYOUT=1 GRAY_OVERLAP=0 PARALLEL_ROWS=0
export AUDIO_STREAM=1 AUDIO_WORKER=1 LINE_EVENTS=0 EARLY_AUDIO=0
cargo test --offline --locked --test stream
for name in queue events early; do
    if [[ $name == events ]]; then export LINE_EVENTS=1; fi
    if [[ $name == early ]]; then export EARLY_AUDIO=1; fi
    bash scripts/check-raster-route "$OUT/stock" "$ROM" compiler/tests/data/yellow-jp-v10.inc
    for route in main alternate; do
        bash scripts/check-raster-route "$OUT/stock" "$RED" "compiler/tests/data/$route.inc"
    done
    FLOOR_STAGE=4 bash scripts/firmware "$ROM" "$OUT/game" "$OUT/$name" board
done
bash scripts/check-raster
```

These commands do not flash the device. Use the authorized [backup and restore procedure](PLAYOUT.md) for physical runs. Host checks compare all pixel bytes, dirty masks, PCM output including partial buffers, and checkpoint streams. The separate single-core Xtensa event-count simulation exercises the scanline events without the board audio worker. It cannot validate concurrent timing.
