# Native CPU and scanline timing on InkBoy

The control is e0cf140 with 55 native regions, the original dispatch layout and local audio. Its capture comes from the previous experiment. The new build retains those generated CPU functions byte for byte. Both use the original panel and audio drivers, board buttons, scripted input and a second core for deferred raster work. Neither uses Wi-Fi, Bluetooth or dynamic frequency scaling.

## Changes

In the DMG whole-line renderer, an adjacent row can provide the transfer length, fetched sprite mask, considered tile mask and window state. This requires completed timing, matching LCDC, SCX, WX, window trigger, sprite count and every sprite X in selection order, and the expected startup delay. This saves sorting and computing penalties on the emulation core. The renderer still snapshots the current tile bytes, object attributes, priorities and palettes and computes the current pixels. Partial or unmatched rows use the existing timing path.

On a partial transfer, the bulk background path can consume pixel 159 and hand off to the existing end-of-transfer logic in the same call. The guard requires a visible line, an enabled background, no window or selected sprites, and an unchanged fine scroll. Other cases keep the existing scalar boundary. No frames, audio samples or guest events are intentionally skipped.

## Reproduce the comparison

Use stable Rust, Cargo and Node.js 24 in the repository root. The strict command exits with status 1 on any frame over budget.

```bash
cargo build --locked
cd benchmarks/geometry
node ../compile.ts
../../target/debug/gbtools geometry .
node check.ts
../../target/debug/gbtools cache-windows solo.trace geom.trace >windows.csv
../../target/debug/gbtools deadlines solo.trace geom.trace --probe host.probe --require-all >strict.csv
```

The analysis verifies capture checksums and guest boundaries. It computes the intersection of late frames from spans, mc, mix, cm and solo before opening geom.trace. The 1,302 selected frames all took more than 15,000 microseconds in those five captures. The overall result includes all completed intervals, including 11 multi-slice LCD transitions. The guest deadline uses elapsed Game Boy dots. Synchronous packing and submission count toward the time, while pacing, e-paper settling and the subsequent live trial are excluded. The scene names and dirty rows come from a matching input script and host replay. A single capture per build cannot quantify repeatability.

## Build privately

Set absolute ROM, SYMS, ESP_RUST, QEMU and INK_DRIVERS paths following README.md and FRAME_DEADLINES.md. Keep inputs, generated code and output images private. Use the hardware dependencies described in HARDWARE_TESTS.md for the optional independent tests. Run from src.

```bash
set -eu
umask 077
mkdir private
git worktree add --detach private/control e0cf140
git worktree add --detach private/trainer 3d12a1c
cargo test --locked --offline
nu scripts/check-raster.nu
nu scripts/check-fetch.nu private/control
for route in main alternate; do
  for mode in 0 1; do
    AUDIO_WORKER=$mode nu scripts/check-raster-route.nu private/control "$ROM" "compiler/tests/data/$route.inc"
  done
done
nu scripts/probe-fetch.nu private/control "$ROM" compiler/tests/data/main.inc
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export RASTER=1 AUDIO_WORKER=0 FUNCTION_MODE=resident
bash private/trainer/scripts/standalone "$ROM" "$SYMS" private/training
bash private/control/scripts/functions "$ROM" private/training private/baseline
nu scripts/functions.nu "$ROM" private/training private/game
diff -qr private/baseline/xtensa private/game/xtensa
cmp private/baseline/src/guest/cartridge.rs private/game/src/guest/cartridge.rs
nu scripts/firmware.nu "$ROM" private/game private/board board
for r in main alternate; do
  REPLAY_ROWS="compiler/tests/data/$r.inc" nu scripts/run.nu "$ROM" private/game "private/$r"
done
nu scripts/check-replay.nu "$ROM" private
```

These commands stop before flashing. Preserve two verified full flash backups and verify device identity, capacity and unchanged contents before a temporary installation. Restore the complete original image and verify it after collecting the trace. The archive contains no ROM, generated guest source, firmware or backups.

## Explain coverage

For the compiled probe use the same environment as the simulator, then run the following from src.

```bash
nu scripts/sim-fetch.nu "$ROM" private/game private/counters
diff <(grep '^R ' private/main/run.log) <(grep '^R ' private/counters/run.log)
grep '^F ' private/counters/run.log | cut -c3- | tr ' ' ',' >../compiled.csv
```

Each row of compiled.csv represents one execution slice. The six fields count calls to complete_row, recalculated transfer timing on redrawn lines, adjacent-row timing hits, calls to dmg_pixels, partial-line reuse hits and bulk completions through the final dot. Other paths such as whole-row cache hits and background batches do not enter all these counters. The probe is a separate Xtensa simulation using the generated code with local deferred rendering. It checks guest checkpoints and measures path frequency. It provides no device timings. The scalar host probe in scripts/probe-fetch.nu is useful for regression testing but its CPU commits work at different boundaries. The analysis uses only the compiled probe for coverage.

## Results on the device

| Metric | Native CPU control | Native CPU with PPU changes |
|---|---:|---:|
| At or below 15 ms | 24,766 (93.932%) | 24,822 (94.144%) |
| Above 15 ms | 1,600 | 1,544 |
| Above guest deadline | 680 | 651 |
| Mean | 9.598 ms | 9.582 ms |
| p99 | 19.081 ms | 18.813 ms |
| Slowest ordinary frame | 31.011 ms | 30.666 ms |
| Longest completed interval | 83.389 ms | 83.494 ms |
| Lab misses | 441 | 434 |
| Firmware bytes | 2,077,520 | 2,078,064 |

The candidate recovered 162 frames and lost 106. Among 1,302 historical misses, 759 improved and 52 met the target. The remaining 1,250 include 378 in the lab. Frame 5748 took 30.666 ms even with 48 fetch-timing hits in the corresponding compiled simulation. Meeting the limit would require a further 15.666 ms off that frame. The longest interval is an LCD transition across 13 slices.

The compiled simulator matched all 99 main and 18 alternate checkpoints. Simulated work fell 1.37% over the historical misses but rose 1.40% on the whole main route and 1.67% on the alternate. The simulated main p99 rose 50.16%. These are simulator workload regressions. Physical measurements determine deadline results. Independent checks reproduced the previous results including nine other-model boot failures and an inconclusive OAM timing_effect test. Pixel, dirty-mask, audio and checkpoint comparisons passed on the two host routes with both local and worker audio. The on-device capture checks timing and input boundaries, without establishing complete accuracy throughout the game.
