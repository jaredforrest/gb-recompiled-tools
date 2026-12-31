# Compiled work RAM access during dense updates

The candidate is opt-in through WRAM_FUSION=1 when generating functions. The baseline is the pulse recording from 186893c. Both physical runs use the same cartridge, scripted controls, two 40 MHz cores, original InkBoy drivers, panel updates, local audio, parallel raster worker and 55 native Xtensa regions. The assembly files match byte for byte. The candidate changes the generated Rust in resident functions. The application grew from 2,078,144 to 2,107,312 bytes.

## Timing and safety

A block can now start with an indirect load, store, arithmetic operation or read-modify-write on work RAM. The compiler checks the address before any register changes. Only C000–DFFF with work RAM bank 1 qualifies. It reserves the combined dot count for the access, subsequent eligible operations and an optional conditional branch. The existing stack guard covers any additional stack traffic. Another dynamic address needs a new guard. Failed checks use the existing scalar path, including mapped bus operations. This avoids combining hardware register accesses or crossing a scheduled event. No graphics or audio work was removed.

The compiler emitted 450 guarded sites. Synthetic functions exercise the last byte of RAM with HL increment, short and exact timing windows, another RAM bank, and carry propagation through a read-modify-write. The main and alternate Xtensa replays matched all 99 and 18 host and baseline checkpoints. The runtime test ROM summaries matched the control, including nine other-model boot failures and the OAM timing_effect test that produced no result in either implementation. These checks sample execution and cannot prove accuracy on every possible input.

## Reproduce

From the archive, use Git, Python 3.11 or later and Node.js. The last command returns a failure if even one frame misses 15 ms.

```bash
git clone source.bundle project
python3 analyze.py
node check.js
python3 deadlines.py pulse.trace hot.trace --probe host.probe --require-all >strict.csv
```

Open index.html for the frame explorer. The 1,205 persistent misses were over 15 ms in all seven earlier captures. The dense group has at least 96 dirty rows in the aligned host probe. Work includes synchronous packing and submission. Deliberate pacing, panel settling and the live trial after the scripted route are excluded. Eleven intervals span multiple execution slices and count toward the deadline. The comparison uses one recording per build and does not control run-to-run noise.

For a private build use the SDK and driver setup in rust/README.md. From rust/ in the combined repository, use the following commands with absolute input and tool paths. The source bundle excludes private inputs, generated code, drivers, flash backups and firmware.

```bash
set -eu
umask 077
cargo test --locked --offline
cargo test --locked --offline --manifest-path compiler/Cargo.toml
cargo test --locked --offline --manifest-path compiler/Cargo.toml --features wram-fusion
mkdir private
git worktree add --detach private/control 186893c
git worktree add --detach private/trainer 3d12a1c
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export RASTER=1 AUDIO_WORKER=0 FUNCTION_MODE=resident
bash private/trainer/scripts/standalone "$ROM" "$SYMS" private/training
bash private/control/rust/scripts/functions "$ROM" private/training private/baseline
WRAM_FUSION=1 nu scripts/functions.nu "$ROM" private/training private/game
diff -qr private/baseline/xtensa private/game/xtensa
nu scripts/firmware.nu "$ROM" private/game private/board board
for r in main alternate; do
  REPLAY_ROWS="compiler/tests/data/$r.inc" nu scripts/run.nu "$ROM" private/game "private/$r"
done
nu scripts/check-replay.nu "$ROM" private
nu scripts/sim-wram.nu "$ROM" private/game private/counters
WRAM_SITES=1 nu scripts/sim-wram.nu "$ROM" private/game private/sitecounts
diff <(grep '^R ' private/main/run.log) <(grep '^R ' private/sitecounts/run.log)
diff <(grep '^R ' private/main/run.log) <(grep '^R ' private/counters/run.log)
```

The separate simulator probe counts successful combined sequences per slice in hits.txt. Its instrumentation is absent from the board. Simulation uses local rendering and does not predict hardware stalls. Before any temporary flash, verify two complete backups, the device identity and current flash contents. Afterward verify the entire 8 MiB against the original and check for the original home menu.

## Device results

Use the default generator for deployment. The default emitted the same cartridge source and native assembly as the control. Enabling fusion reproduced the complete private crate used for the benchmark. Both compiler configurations passed 29 tests each. The original device contents matched the backup across all 8 MiB after restoration and the home menu booted.

| Measurement | Control | Fusion |
| --- | ---: | ---: |
| Frames within 15 ms | 24,911 | 24,814 |
| Frames over 15 ms | 1,455 | 1,552 |
| Dense frames over 15 ms out of 15,336 | 1,330 | 1,409 |
| Missed guest deadlines | 606 | 657 |
| Mean work in ms | 9.429 | 9.520 |
| 99th percentile in ms | 18.560 | 18.754 |
| Worst single slice frame in ms | 27.858 | 29.305 |
| Worst complete interval in ms | 83.545 | 86.101 |
| Instruction cache misses | 34,870,445 | 36,462,909 |

Fusion recovered 88 misses and introduced 185. On dense frames it recovered 78 and introduced 157. Frame 2 was the worst interval and spanned 13 slices. Both captures reported 4,269 panel updates. The panel's optical response and sound quality were not independently measured.

Across 99 windows, instruction cache misses rose in all 99 and total work rose in 97. The instruction miss rate rose from 1.2014% to 1.2476%. This is consistent with a code footprint penalty, although the comparison does not isolate guard costs, code placement and cache stalls.

Simulated work fell 1.524% overall and 4.709% on the 1,330 previously late dense frames. Those frames used the combined sequence 178,977 times yet took 93 microseconds longer on average on hardware. The separate probe recorded 1,124,138 executions on the main route.

From the combined repository root, compare the sanitized captures with the Rust tool. The strict option deliberately fails on the measured regression.

```bash
cargo run --locked -- deadlines benchmarks/geometry/pulse.trace benchmarks/geometry/hot.trace --probe benchmarks/geometry/host.probe --require-all >paired.csv
```

## Concentration by site

The second probe kept one counter per generated sequence. Both instrumented replays matched all 99 checkpoints and their totals agree. Of 450 sites, 170 never took the fast path on this route. The top 40 accounted for 942,975 of 1,124,138 uses (83.9%). The top 100 accounted for 1,082,933 uses. These are successful executions, not measured time savings. A smaller candidate selected by successful use needs its own hardware comparison. The probe writes sites.txt in emission order. The archive includes only sorted counts in site-hits.txt.

```bash
sort -nr private/sitecounts/sites.txt >site-hits.txt
awk 'NR<=40 {top+=$1} $1==0 {unused++} {total+=$1} END {print NR,unused,top,total}' site-hits.txt
```
