# Native execution, code locality and parallel audio at 40 MHz

The reference is perf/spans at 3d12a1c. The new build uses the same ROM, training weights and script. The benchmark times playback, synchronous screen packing and submission, input and audio handling. Intentional pacing, subsequent optical response and the live-input trial are outside the per-frame results. The worker totals include the 12-second live trial. Each comparison includes all completed intervals, even multi-slice LCD transitions. The simulator uses local completion. Only physical captures provide microseconds.

## Implementation

* The Xtensa lowering pass now supports guarded loads, stores, arithmetic and increment/decrement through HL in linear WRAM. It checks the guest event budget and address range at block entry and exits to the original path on guard failure. The resident generator considers more loop candidates, keeps registers live across basic blocks, and permits chains of up to eight hot blocks. Native region count increased from 21 to 55.
* For large resident functions with hot sites, low-frequency entries move into a separate cold switch. All entry points remain reachable. This affects 14 bodies on this input. Use the instruction-bus misses and accesses in windows.csv to evaluate the complete change. The counters cover both cores and cannot isolate individual cache stall durations.
* With RASTER=1 and AUDIO_WORKER=1 the existing core 1 task also accepts a deferred DMG audio interval once at least 32,768 cycles have accumulated. The job carries the exclusive APU pointer, elapsed dots and starting divider. The CPU may accumulate more time in parallel. A new offer, register access, divider reset or slice completion joins any claimed job or reclaims an unclaimed one before touching the APU. The worker uses the original sequencer, channel, filter and resampler code with the fixed InkBoy callback. It never reads the live CPU context. The worker stack increases from 4 to 6 KiB. Audio can run on the producer if the panel core is busy. The feature is opt-in.

## Reproduce from the extracted archive

Use Git, Python 3.11 or later and Node.js. The strict command returns nonzero if a single completed interval exceeds 15,000 microseconds.

```bash
git clone -b perf/mixcpu source.bundle src
python3 analyze.py
node check.js
python3 src/scripts/cache_windows.py spans.trace mc.trace >comparison.csv
python3 src/scripts/deadlines.py spans.trace mc.trace --probe host.probe --require-all >strict.csv
```

For fresh builds, use README.md and FRAME_DEADLINES.md for the SDK and original driver setup. Supply absolute paths in ROM, SYMS, INK_DRIVERS, QEMU and ESP_RUST. Run the following from src. The host comparison uses private temporary files for the pixel and PCM streams. Keep private inputs, generated code, firmware and flash backups out of version control.

```bash
set -eu
umask 077
mkdir private
git worktree add --detach private/control 3d12a1c
cargo test --locked --offline
cargo test --locked --offline --manifest-path compiler/Cargo.toml
bash scripts/check-raster
for r in main alternate; do
  bash scripts/check-raster-route private/control "$ROM" "compiler/tests/data/$r.inc"
done
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export FUNCTION_MODE=resident RASTER=1 AUDIO_WORKER=1
bash private/control/scripts/standalone "$ROM" "$SYMS" private/training
bash scripts/functions "$ROM" private/training private/game
bash scripts/firmware "$ROM" private/game private/board board
bash scripts/native-check private/game "$ROM" private/oracle
for r in main alternate; do
  REPLAY_ROWS="compiler/tests/data/$r.inc" bash scripts/run "$ROM" private/game "private/$r"
done
bash scripts/check-replay "$ROM" private
```

These commands stop before flashing. For the hardware test verify the device identity and current full flash against two matching private backups, then restore and verify the whole flash after collecting the complete trace. Reuse the same training rows and weights. Only the input tables are read from private/training by scripts/functions.

Generate the other images from the same training data in the same shell.

```bash
git worktree add --detach private/compact origin/perf/compactmix
AUDIO_WORKER=0 bash private/control/scripts/firmware "$ROM" private/training private/ref-board board
bash private/compact/scripts/functions "$ROM" private/training private/compact-game
AUDIO_WORKER=1 bash private/compact/scripts/firmware "$ROM" private/compact-game private/compact-board board
AUDIO_WORKER=0 bash private/compact/scripts/firmware "$ROM" private/compact-game private/solo-board board
cp -r private/game private/audio-game
cp private/training/src/guest/cartridge.rs private/audio-game/src/guest/
cp private/training/xtensa/cart_funcs_native.S private/audio-game/xtensa/
AUDIO_WORKER=1 bash scripts/firmware "$ROM" private/audio-game private/audio-board board
```

## Evidence and scope

Each run covers one pass of the same scripted route. The control is a prior recorded pass. Results measure the builds as linked, including the effects of code placement, contention and interrupt variability. Small differences between runs are provisional. Guest misses use each interval's elapsed Game Boy dots, a separate test from the requested fixed 15 ms threshold. Neither test measures how quickly the e-paper settles.

The two generated layouts matched the reference at 99 main and 18 alternate simulator checkpoints. A separate Xtensa interpreter comparison exercised 55 native paths with 14,080 randomized states, 12,493 with nonempty execution. Paired host runs compared the threaded worker against the scalar control over both routes, including every pixel, dirty mask and PCM byte. The raster tests checked 19,200 snapshots. The accuracy logs matched the previous results, including nine failures for other hardware models and an inconclusive OAM timing_effect diagnostic. No full-game guarantee follows from these tests. The physical timings do not verify the analog sound or every displayed pixel.

## Reading the files

* The trace tags spans, mix, solo, cm and mc map to before, audio, solo, compact and after in the CSVs. The final build uses split dispatch and longer chains together.
* contrasts.csv reports candidate minus control for each matched pair of builds. Negative timing deltas mean less work. The late-in-left subset selects the misses in that particular control.
* common.csv lists intervals that missed on all five builds. The packing subtraction in bands.csv is a diagnostic bound using measured synchronous costs. It does not simulate removing the display or predict changes in cache behavior.
* Use the original weights to reproduce these results. Different symbols, SDKs, compiler versions or training routes can change placement. The archive excludes the ROM, symbols, generated game code, device backups and firmware.

## Device results

All runs used the 40 MHz configuration. Each contains 26,366 completed intervals from 26,426 slices. Eleven intervals span multiple slices and count against the fixed limit. Times in the table are milliseconds. The last column uses the guest clock.

| Build | Within 15 ms | Over | Mean | p99 | Worst single | Worst overall | Guest misses |
|---|---:|---:|---:|---:|---:|---:|---:|
| Prior reference | 93.784% | 1639 | 9.612 | 19.051 | 31.171 | 144.874 | 691 |
| Audio worker | 93.511% | 1711 | 9.752 | 19.148 | 30.433 | 136.932 | 735 |
| Expanded native CPU | 93.932% | 1600 | 9.598 | 19.081 | 31.011 | 83.389 | 680 |
| Expanded CPU and worker | 93.564% | 1697 | 9.706 | 19.088 | 30.446 | 82.770 | 689 |
| Expanded CPU, worker and split dispatch | 93.427% | 1733 | 9.700 | 19.073 | 30.220 | 82.922 | 710 |

Use perf/compactmix at e0cf140 with AUDIO_WORKER=0 for the fastest observed variant. Its 2,077,520-byte application recovered 149 misses and introduced 110. The lab improved from 465 misses to 441. The overall p99 rose by 30 microseconds. A clean generation from local ROM and symbols reproduced the training tables and all three CPU outputs byte for byte.

Audio offloading raised the median paired time by 156 microseconds on the old CPU and 111 on the expanded CPU. Instruction bus misses fell 0.26% for the native-only build against control. With audio offloading they rose 3.03% for the expanded CPU and 1.36% with split dispatch. The layout change reduced misses on the bus relative to the other worker layout but added 36 late frames. Keep both experiments optional.

All five recordings missed the same 1,302 intervals, including 389 in the lab. Of these, 1,200 had at least 96 dirty rows in the matched host probe. Subtracting measured packing from each recording still leaves 1,092 shared misses. Investigate CPU execution and PPU work together on these intervals. Density alone does not establish causation. Frame 5748 in the lab took 31.011 ms in the fastest build. Meeting 15 ms on that ordinary frame requires removing about 640,440 cycles from its critical path at 40 MHz.
