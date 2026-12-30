# Queued DMG audio and scanline events on InkBoy

The [parallel tile experiment](PARALLEL_ROWS.md) identified free time on core 1 but made the overall replay slower. These experiments use the [interrupt build](IRQ.md) as the reference, with the parallel VRAM mirror off. All use the same 40 MHz clock, DMG mode, display driver, PCM output and button replay. The objective is to reduce elapsed work and playback stalls. Idle time during pacing or panel waits is useful for battery life.

## Experiments

1. **Audio queue** replaces the one-at-a-time handoff with an eight-entry queue. Each entry represents an already elapsed DMG interval with its original DIV value. Core 0 can keep publishing while core 1 mixes earlier intervals. The publication threshold is 16,384 dots. Long HALTs can publish larger intervals. Queue capacity, register access, DIV resets and slice boundaries force synchronization. The producer reclaims unclaimed work at a barrier. Only one thread owns the APU and PCM sink at a time.
2. **Queue and scanline events** additionally advances directly from the start of a plain DMG transfer to its final dot when the current tick covers startup and all 160 pixels. It keeps partial-line reuse and dirty-mask semantics. Window-enabled lines, selected objects, tracing, short transfers and color hardware retain their existing paths. The two early OAM edges can be crossed together when only HBlank can request STAT and both edges are covered.
3. **Early audio** also publishes long reserved HALT audio before graphics catch-up. DIV and serial timing remain on the producer. This lets the worker render while core 0 processes the same guest interval. The path excludes tracing and HDMA stalls.

No replay positions or ROM addresses select these paths. Each experiment is opt-in. Physical playout with the queue is restricted to the fully instrumented output stage while the playback integration is experimental.

## Reproduction

Start in the rust directory with the toolchains, environment, trained private interrupt crate, rows and probe list from [IRQ.md](IRQ.md). Set IRQ_GAME to that crate and use a fresh private OUT. The three builds are cumulative. For the measured hardware sources use commit `b5a66d3`. For the later latch experiment use current main and include `bus.rs` in the module copy. The earlier generated cartridge uses the inline CPU window from the interrupt run.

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

## Matched InkBoy results

Each recording covers 10,784 frame intervals and 10,831 slices. All 51 checkpoints per run agreed with the interrupt baseline, including gameplay state, image signatures, sample counts and guest interpreter and HALT counts. Both CRCs and all guest frame markers and cycle deltas passed in every run. The three new builds each matched complete host pixel, dirty-mask and PCM streams on Yellow and both Red routes. Both raster test modes passed 9,600 snapshots each. A separate queue test verified ordering across 100,000 intervals, including saturation and reclaim.

| Metric | [Interrupts](../benchmarks/floor/irq.trace) | [Queue](../benchmarks/floor/queue.trace) | [Events](../benchmarks/floor/events.trace) | [Early](../benchmarks/floor/early.trace) |
|---|---:|---:|---:|---:|
| Strictly below 15 ms | 7,039 | 6,850 | 7,130 | 8,001 |
| Mean work in ms | 13.988 | 14.393 | 14.169 | 13.176 |
| Opening frames 353–412 mean in ms | 31.083 | 30.028 | 29.117 | 30.561 |
| Lab frames 6,827–10,784 mean in ms | 15.665 | 15.784 | 15.547 | 14.589 |
| Single-slice frames over 20 ms | 858 | 913 | 859 | 772 |
| Adjacent pairs both over 20 ms | 290 | 337 | 310 | 310 |
| Worst single-slice frame in ms | 44.845 | 52.117 | 51.857 | 52.560 |
| Late slices | 2,873 | 3,782 | 2,877 | 1,811 |
| Peak delay in ms | 991.930 | 3,015.088 | 2,903.248 | 2,889.501 |
| Dropped audio blocks | 125 | 307 | 291 | 282 |
| Skipped panel slots | 1,236 | 1,484 | 1,497 | 1,496 |
| Core 1 wait samples, opening | 80.4% | 75.0% | 74.1% | 75.8% |
| Core 1 wait samples, lab | 49.1% | 38.0% | 37.9% | 37.3% |

All three new runs used external panel history after the larger worker stack allocation. The reference used internal history. The new runs are directly comparable to each other. Comparisons with the earlier baseline include the change in placement. Clock probes spanned 39,982–39,994 kHz. Single runs with sampling cannot establish small differences precisely.

Publishing audio early was the largest gain. Core 1 processed 12,370 audio jobs covering 610,985,121 guest dots. Core 0 reclaimed 667 jobs. In the lab, core 0 audio fell from 15.5% of samples with scanline events to 9.0% with early publication. The opening is different. Timing and CPU work still occupy most of core 0 while core 1 runs out of independent jobs. Driving idle samples to zero would not in itself reduce frame times.

## Repeated wave-level writes

The existing audio worker disabled the NR32 identical-write shortcut because the live APU could be changing on another core. A separate reference simulation counted 28,239 such writes across 97 slices in the first 660. None were in slices 364–423. In those 97 slices, hardware work increased from 2.118 seconds in the reference to 4.184 seconds with early audio. See the [per-slice comparison](../benchmarks/floor/level.csv). The count identifies the affected slices using the reference shortcut. It does not attribute every timing difference to that shortcut.

The follow-up option `AUDIO_LATCH=1` allows identical active writes in a reserved CPU interval only while the producer owns the APU. Pending jobs and level changes use the original ordered bus path. In the single-core simulator with the queue and scanline events, this reduced synchronization calls from 35,526 to 7,291 and PPU calls from 31,862 to 5,863 in the affected slices. Both simulated checkpoint streams matched. The [slice data](../benchmarks/floor/level.csv) uses the first 660 slices and selects rows with positive `identical_writes` for the 97-slice comparison. The instrumented reference counts each early return on an identical NR32 write before enabling the audio worker. The simulation consumes queued jobs immediately on the same thread. It cannot predict scheduling or device speed.

To reproduce the paired counts using the current source, also copy `src/guest/bus.rs` into the trained crate's guest directory. After the preceding setup, run

```bash
head -2 "$REPLAY_ROWS" >"$OUT/burst"
export EARLY_AUDIO=0 AUDIO_STREAM=1 LINE_EVENTS=1
for level in 0 1; do
    AUDIO_LATCH=$level bash scripts/event-count "$ROM" "$OUT/game" "$OUT/burst" "$OUT/probe$level"
done
```

For the next physical candidate set `AUDIO_LATCH=1 EARLY_AUDIO=1 LINE_EVENTS=1 AUDIO_STREAM=1` with the same stage 4 build settings. This combination passed all three host route comparisons and cross-compiled to 2,320,224 bytes. It has not run on the InkBoy. Keep the original default pending hardware confirmation because the early-audio run still had more severe stalls and dropped blocks. The original 8 MiB device image was verified after the three runs and booted to Games.
