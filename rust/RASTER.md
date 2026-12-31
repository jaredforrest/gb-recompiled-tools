# Parallel scanline drawing on InkBoy

The control is perf/next15 at fd1a08d. The comparison uses its retained uninstrumented hardware trace and the same scripted input, clock, panel, audio and button code. Only the main route is timed on physical hardware. The alternate route provides additional regression coverage.

## Execution and ownership

Enable RASTER=1 when building the firmware. Core 0 retains instruction execution, memory access, interrupt scheduling, LCD registers, object fetch penalties and all guest-visible timing. Once a whole line is known, the existing saved line key holds its exact tile bytes, palettes, scroll, window and object data. Core 0 stores the line number, vertical scroll and clipping bounds in a small list. Each eligible line stays immutable until the consumer finishes. No second copy of the framebuffer or live reads of guest VRAM are required.

Every 32 eligible redraws before line 136 the producer may offer a batch to the existing core 1 packing task. The worker uses a release/acquire handoff to claim the batch, writes only its own completed rows and releases the shared strip cache. At a barrier the producer can cancel an unclaimed offer, wait for claimed work and draw the remaining rows locally. Partial transfers remain synchronous. The code drains before shared strip use, LCD disable, frame wrap, line invalidation and slice completion. Display packing starts after this barrier. The panel task and original display drivers remain active. The worker stack increases from 2,560 to 4,096 bytes.

The two totals in raster.txt count queued rows drawn on the worker and locally, including the final 12 seconds of live input. They exclude reused rows and direct partial draws. They quantify work distribution, not simultaneous CPU cycles. The 15 ms measurements include waiting for the worker, synchronous packing and submission. They exclude deliberate pacing and optical response.

## Reproduce the analysis

Extract the archive, open index.html locally or run the commands below with Python 3.11+, Node.js and Git. The strict gate exits nonzero if any completed interval exceeds 15,000 µs. Eleven multi-slice intervals remain in the total.

```bash
git clone -b perf/raster source.bundle src
python3 analyze.py
node check.js
python3 src/scripts/cache_windows.py next15.trace raster.trace >comparison.csv
python3 src/scripts/deadlines.py next15.trace raster.trace --probe host.probe --require-all >strict.csv
```

## Rebuild privately

Follow README.md and FRAME_DEADLINES.md for toolchains and external InkBoy drivers. Supply ROM, SYMS, QEMU, ESP_RUST and INK_DRIVERS as absolute paths. The host comparison uses private temporary files containing pixels and deletes them on exit. The archive excludes game content and firmware backups. Run these commands inside src.

```bash
set -eu
umask 077
mkdir private
git worktree add --detach private/control fd1a08d
cargo test --locked --offline
cargo test --locked --offline --manifest-path compiler/Cargo.toml
nu scripts/check-raster.nu
for r in main alternate; do
  nu scripts/check-raster-route.nu private/control "$ROM" "compiler/tests/data/$r.inc"
done
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export FUNCTION_MODE=resident
bash private/control/scripts/standalone "$ROM" "$SYMS" private/training
nu scripts/functions.nu "$ROM" private/training private/game
diff -qr private/training/xtensa private/game/xtensa
cmp private/training/src/guest/cartridge.rs private/game/src/guest/cartridge.rs
export RASTER=1
nu scripts/firmware.nu "$ROM" private/game private/board board
for r in main alternate; do
  REPLAY_ROWS="compiler/tests/data/$r.inc" nu scripts/run.nu "$ROM" private/game "private/$r"
done
nu scripts/check-replay.nu "$ROM" private
```

These commands stop before flashing. Use a verified full backup and restore process for temporary physical runs. Retain the same radio, audio, panel and input settings. Capture through COMPLETE, including the raster counters. Use the previous control's generated sources only to compare outputs. The new build requires no previous generated source as input.

## Accuracy checks

The two-thread host test compares 9,600 synthetic snapshots in immediate, delayed and threaded modes. The route test compares every framebuffer byte, dirty masks and checkpoint digests for both scalar replays against fd1a08d. The Xtensa simulator exercises deferred rendering with local completion. It checks CPU, memory, framebuffer and audio digests at 99 main and 18 alternate checkpoints. The physical build uses the actual second core. Its timing trace can verify matching guest slice boundaries, but does not capture every pixel. Host hardware tests are unchanged, including nine other-model boot checks outside DMG and the inconclusive OAM timing_effect test. These checks cannot establish whole-game accuracy.

## Physical result

The board reported 39.992–39.993 MHz. The temporary benchmark used the exact same generated cartridge Rust and native assembly as the reference. Its application grew by 1,504 bytes to 2,065,920. The physical timing stream matched all 26,426 guest boundaries. Core 1 drew 99,392 queued lines and core 0 finished 177,893 locally, including live play. These numbers do not include direct partial lines. The scalar host test has different synchronization intervals, so its row counts are not comparable to target counts.

| Metric | Prior | Parallel |
| --- | ---: | ---: |
| At most 15 ms | 24,439 | 24,592 |
| Over 15 ms | 1,927 | 1,774 |
| Guest duration exceeded | 850 | 764 |
| Mean ms | 9.716 | 9.651 |
| p99 ms | 19.593 | 19.244 |
| Worst single slice ms | 30.531 | 30.516 |
| Longest interval ms | 144.871 | 144.987 |
| At least 20 ms | 199 | 172 |
| Total excess seconds | 4.613 | 4.102 |

Of the original misses, 1,308 ran faster and 258 met budget. Another 105 intervals exceeded budget for the first time. There were 1,630 misses with at least 96 dirty rows. The lab went from 504 to 482 misses, the walk to Viridian from 224 to 225. Frame 5,748 in the lab was essentially unchanged, with only 0.698 ms of synchronous packing. All 11 multi-slice intervals remained over 15 ms. The main and alternate simulated work totals increased by 1.703% and 0.144% respectively when completing locally. Each physical build has one capture. Run-to-run jitter and code layout can affect individual results.

The next experiment should count queued, directly rendered and locally reclaimed rows per late interval, plus worker wait cycles. That separates lack of eligible work from worker contention and tests whether smaller batches are justified before adding more notifications.
