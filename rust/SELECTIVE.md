# Selecting compiled work RAM accesses by measured use

The generator accepts a maximum number of fused sites. With the same ROM, function map, visits, profile and compiler it produces deterministic code. It ranks successful guarded accesses, skips unused sites and breaks ties by emission order. These counts do not tell the compiler what values a guest register will contain. The generated code still checks the address, RAM bank and available time at runtime. At unselected sites, the first instruction uses scalar lowering and the suffix remains eligible for normal register promotion. Neither mode changes the frame scheduler, panel driver, audio path or clock.

We chose the top 40 of 450 sites before the run. The earlier probe recorded 942,975 successful uses at those sites out of 1,124,138. The choice targets code size and instruction cache pressure. It cannot guarantee a speedup because a successful guard has a cost and the compiler can change code placement.

## Private build

Start in rust/ with the absolute SDK, driver and ROM paths from README.md and FRAME_DEADLINES.md. The trainer from the earlier history lives at the root of its checkout. Keep the private directory outside any public commit. Use each output directory only once.

```bash
set -eu
umask 077
cargo test --locked --offline --manifest-path compiler/Cargo.toml
cargo test --locked --offline --manifest-path compiler/Cargo.toml --features wram-fusion
mkdir private
git worktree add --detach private/trainer 3d12a1c
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export RASTER=1 AUDIO_WORKER=0 FUNCTION_MODE=resident CART_PSRAM=1
export INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
unset WRAM_PROFILE WRAM_LIMIT WRAM_FUSION
bash private/trainer/scripts/standalone "$ROM" "$SYMS" private/training
nu scripts/functions.nu "$ROM" private/training private/control
WRAM_FUSION=1 nu scripts/functions.nu "$ROM" private/training private/full
WRAM_SITES=1 nu scripts/sim-wram.nu "$ROM" private/full private/probe
export WRAM_PROFILE="$PWD/private/probe/sites.txt"
WRAM_LIMIT=0 nu scripts/functions.nu "$ROM" private/training private/zero
diff -qr private/control private/zero
WRAM_LIMIT=40 nu scripts/functions.nu "$ROM" private/training private/game
diff -qr private/control/xtensa private/game/xtensa
unset WRAM_PROFILE
nu scripts/firmware.nu "$ROM" private/game private/board board
for r in main alternate; do
  REPLAY_ROWS="compiler/tests/data/$r.inc" nu scripts/run.nu "$ROM" private/game "private/$r"
done
nu scripts/check-replay.nu "$ROM" private
nu scripts/sim-wram.nu "$ROM" private/game private/counters
for dir in probe counters; do
  diff <(grep '^R ' private/main/run.log) <(grep '^R ' "private/$dir/run.log")
done
```

Use the original ordered private counters. The sorted distribution in the archive cannot select the right sites. New probes also emit sites.txt.sha256 to match the ROM, unrestricted cartridge source and counters before generation. Existing profiles without that file support only length and format checks. This experiment used the earlier private probe, verified all selected code sequences against the original order and regenerated the same candidate with the sidecar. A deliberately altered count was rejected.

These commands stop before flashing. Verify the device identity, two full backups and current flash contents before temporary installation. Restore and verify all 8 MiB afterward, then check the original home menu.

## Comparing recorded results

The on-device deadline is at most 15,000 microseconds per complete guest frame. Timings include synchronous packing and panel submission. Pacing, subsequent optical changes and the separate live control trial are excluded. Eleven intervals span multiple execution slices. All count toward the target. Host replay supplies dirty row counts. Simulator counters are collected separately from board timing. Training and evaluation overlap on the main route. The alternate replay checks correctness but provides no physical speed measurement. One device recording per build cannot establish whole-game coverage or isolate small changes from run-to-run variation.

From the combined repository root, run the strict Rust check. It returns failure on any missed deadline.

```bash
cargo run --locked -- deadlines benchmarks/geometry/pulse.trace benchmarks/geometry/pick.trace --probe benchmarks/geometry/host.probe --require-all >paired.csv
```

In the standalone results archive use Python 3.11 or later, Git and Node.js.

```bash
git clone source.bundle project
python3 analyze.py
node check.js
python3 deadlines.py pulse.trace pick.trace --probe host.probe --require-all >strict.csv
```

Open index.html to compare all three builds. The persistent group missed the deadline in each of the eight prior recordings. The separate misses.csv ranks all candidate overruns by time above 15 ms. The packing column estimates whether even zero synchronous packing cost would suffice if all other work stayed fixed.

## Measured results at 40 MHz

| Measurement | Baseline | All 450 | Top 40 |
| --- | ---: | ---: | ---: |
| Application bytes | 2,078,144 | 2,107,312 | 2,080,688 |
| Frames at or below 15 ms | 24,911 | 24,814 | 24,952 |
| Missed 15 ms | 1,455 | 1,552 | 1,414 |
| Misses on 15,336 dense frames | 1,330 | 1,409 | 1,281 |
| Misses against the guest time budget | 606 | 657 | 604 |
| Average work in ms | 9.429 | 9.520 | 9.396 |
| 99th percentile in ms | 18.560 | 18.754 | 18.502 |
| Slowest single-slice frame in ms | 27.858 | 29.305 | 28.564 |
| Slowest complete interval in ms | 83.545 | 86.101 | 83.748 |
| Instruction cache misses | 34,870,445 | 36,462,909 | 35,089,438 |

The top 40 met 94.637% of deadlines. Compared with the baseline, 137 frames recovered and 96 newly missed. Dense frames with at least 96 dirty rows recovered 129 and lost 80. The application used 2,544 extra bytes. The board reported 4,273 panel updates. The measured clock samples were 39.985–39.992 MHz. Panel appearance and speaker output were not assessed independently.

The strict target failed. Across all nine captures 1,169 frames consistently exceeded 15 ms. Of 1,403 single-slice misses, 100 took more than 20 ms. Oak’s lab contributed 56 of those, including frame 5748 at 28.564 ms with 144 dirty rows, 145 fused accesses and 1.146 ms of synchronous packing. It needs a 47.49% reduction. Even with zero packing time, 1,172 complete intervals would remain over 15 ms if other costs held constant. The largest interval, frame 2, covered 13 slices and 201.79 ms of guest time. It missed the fixed target even though the guest time budget was met.

All 99 main and 18 alternate Xtensa checkpoints matched the baseline and the scalar host. The main counter replay matched all 99 and recorded exactly 942,975 uses. Simulated work changed by +0.045% overall on the main route, −1.954% on previously late dense frames and +1.994% on the alternate route. The alternate 99th percentile rose 51.809% in simulation. Keep selection opt-in pending a physical test of other inputs and repeated measurements. The 29 default and 30 feature-enabled compiler tests passed. Hardware and ROM comparison summaries matched the control, including the existing nine other-model boot failures and one inconclusive OAM timing test.

The complete device flash matched the verified 8 MiB backup after restoration. The original home menu started successfully.
