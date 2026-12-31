# Moving LCD timing and pixels together

See [the subsequent streaming pipeline and repeat tests](PIPELINE.md).


One physical InkBoy run per build, Yellow JP v1.0, 40 MHz per core, DMG mode, full stage 4 panel and audio. Each run used the same first 51 replay rows, 10,831 slices and 10,784 guest frames. All 51 state and monochrome checkpoints matched for each build. The original 8 MiB image was verified before testing and after restoration. The original menu booted.

| Build | Mean work ms | Under 15 ms | Ordinary >20 ms | Adjacent pairs >20 ms | Late slices | Panel calls | Dropped audio blocks |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Latch control](../benchmarks/floor/latch.trace) | 12.929 | 7,991 (74.10%) | 762 | 281 | 1,306 | 2,404 | 95 |
| [PPU worker](../benchmarks/floor/ppu.trace) | 12.875 | 8,048 (74.63%) | 668 | 193 | 1,341 | 2,077 | 109 |
| [Worker plus CPU window](../benchmarks/floor/window.trace) | 13.315 | 7,583 (70.32%) | 1,003 | 439 | 2,086 | 2,063 | 139 |

Ordinary frames occupy one slice. Pairs include all frames and overlap. Work excludes pacing. Late slices use the existing 18 ms video and 45 ms audio playout settings. Panel calls are software submissions, not optical measurements. One run cannot resolve small changes reliably.

## What moved

The worker accepts settled LCD intervals of at least 4,096 dots, runs the PPU including its interrupt effects and drains the raster queue. The producer mixes audio and joins before inspecting interrupts. It can reclaim an unstarted job. The additional window experiment publishes already charged dots during compiled execution under stricter guards including no enabled STAT source and a cutoff before VBlank. A commit joins the job and accounts for these dots once.

The worker processed 602,588,044 of 760,277,368 dots (79.3%) and 190,040 of 194,273 queued rows. The producer accumulated 29.57 seconds waiting inside joins. Audio moved back to the producer for most of these intervals. The extra window path covered only 33,652 remote dots. Its build also changed the layout of compiled timing helpers, so the timing difference cannot be attributed solely to the window guard.

* Lab frames 6,827–10,784 improved from 61.45% to 65.99% under 15 ms with the worker. Pairs over 20 ms fell from 95 to 43. Sampled core 1 interrupt wait fell from 37.0% to 24.8%. On core 0, 735 of 3,797 samples landed in the graphics join.
* Opening frames 353–412 averaged 30.60, 30.65 and 31.24 ms. All 60 exceeded 20 ms in each run. Sampled core 1 interrupt wait was 76.7%, 76.3% and 76.2%. In the worker run 482 of 1,839 core 0 samples landed in s3_tick_devices. These are regional program counter samples, not whole-device utilization.

Keep both changes experimental. The next measurement should separate short tick calls by length and reason for synchronization in the opening. Long intervals alone leave the opening unchanged. Measure time blocked at the join and panel throughput alongside CPU frame counts.

## Reproduction

Use the private trained crate, baseline source, environment, and rows from [STREAM.md](STREAM.md), including the bus and audio latch changes. Keep the generated cartridge and gbrt files. Start with a fresh private output directory for each build. The measured control used the pre-worker runtime, the worker used the original inline CPU window and no prefix instrumentation, and the window build used the source in 12f4f6d. Later helper extraction can affect code layout. These steps reproduce the configurations without assuming binary identity.

```bash
set -eu
umask 077
export RASTER=1 CLIP_JOBS=1 PC_SAMPLE=1 PLAYOUT=1 GRAY_OVERLAP=0 PARALLEL_ROWS=0
export AUDIO_STREAM=1 AUDIO_WORKER=1 AUDIO_LATCH=1 LINE_EVENTS=1 EARLY_AUDIO=1
export FLOOR_STAGE=4 REPLAY_ROWS="$OUT/rows" DUAL_SLICES="$OUT/slices"
dest="$OUT/game/src/guest"
cp src/guest/{mod,bus,ppu_job,ppu_window,raster,raster_draw,raster_fetch,tick}.rs "$dest/"
cp src/guest/{cpu_window,cpu_timing,constant_poll,deadlines}.rs "$dest/"
cp src/guest/tick/parallel.rs "$dest/tick/"
cargo test --offline --locked --test ppu_job
for name in latch ppu window; do
    export PPU_WORKER=0 PPU_WINDOW=0
    if [[ $name != latch ]]; then export PPU_WORKER=1; fi
    if [[ $name == window ]]; then export PPU_WINDOW=1; fi
    nu scripts/check-raster-route.nu "$OUT/stock" "$ROM" compiler/tests/data/yellow-jp-v10.inc
    for route in main alternate; do
        nu scripts/check-raster-route.nu "$OUT/stock" "$RED" "compiler/tests/data/$route.inc"
    done
    nu scripts/firmware.nu "$ROM" "$OUT/game" "$OUT/$name" board
done
```

The nine host comparisons matched full framebuffer, dirty-mask and PCM streams with checkpoints. The two experimental Xtensa simulator runs completed all 51 rows. These checks do not establish whole-game accuracy or guarantee presentation timing. The public traces omit the cartridge, firmware, symbols, backups and device identifiers.
