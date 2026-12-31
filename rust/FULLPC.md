# Full-route profiling at 40 MHz

The control is the accepted block8 timing trace described in DENSE15.md. The fixed target set is every completed interval over 15,000 µs in that trace. Of 2,091 targets, 1,909 have at least 96 dirty rows according to the host replay. Compare all 26,366 intervals as well to count new misses. The 11 intervals spanning multiple slices include display transitions. They count toward the strict goal.

## Profile

The separate profiling run uses the control's generated cartridge crate. The sampler records interrupted instruction addresses on the replay core at the 1 kHz tick. Variable-length records fit the full route in external RAM. Check the sample stream and timing trace independently against their checksums and join by guest slice. Use only the uninstrumented captures for deadlines. Periodic samples can alias with regular work. They do not measure cache stall duration, optical refresh or the other core's utilization. Inlined bus operations count with their enclosing function.

Of 249,052 samples, 35,987 belong to the baseline misses. Compiled bodies account for 37.0% of those samples, scanline and other PPU work 22.7%, audio 11.2%, CPU helpers 8.3%, memory helpers 6.3% and bulk memory functions 5.2%. Dispatch alone accounts for 1,356 samples, complete_row for 2,705, ppu_tick for 2,159 and memcmp for 766. Use the dashboard to see the counts by frame. The memory column covers memory helpers only.

## Changes

* Chain up to four hot blocks within a resident function while retaining original entry points. A continuation requires the expected guest PC. Timing and interrupt exits still apply. This training input formed 246 runs covering 782 blocks.
* Cache 256 successful dispatch lookups on the single replay owner. An exact physical offset tag distinguishes switched banks. Failed lookups and collisions take the existing lookup path.
* Compare the exact 21 tile words in aligned pairs plus the tail, with an unaligned fallback. Avoid duplicate comparisons and redundant scratch initialization when overwriting a strip. Keep priority, scroll and device timing intact.

## Repeat from the results directory

```bash
git clone -b perf/next15 source.bundle src
python3 src/scripts/pc_samples.py block8.trace profile.trace profile.nm --per-frame sample-frames.csv >samples.csv
python3 analyze.py
node check.js
python3 src/scripts/cache_windows.py block8.trace next15.trace >comparison.csv
python3 src/scripts/deadlines.py block8.trace next15.trace --probe host.probe --require-all >strict.csv
```

The final command fails for any miss. The traces omit identifiers and cartridge data. For fresh hardware captures use the verified backup and restore procedure in the project documentation. Keep the same panel, audio, buttons and playback script. Run the sampler separately.
Use README.md and FRAME_DEADLINES.md in src to configure the SDK patch, compiler and external drivers. Set ROM, SYMS, ESP_RUST, QEMU and INK_DRIVERS to local inputs. To build without flashing, from src run

```bash
set -eu
umask 077
mkdir private
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export FUNCTION_MODE=resident
cargo test --locked --offline
cargo test --locked --offline --manifest-path compiler/Cargo.toml
git worktree add --detach private/reference ddf1b43
bash private/reference/scripts/standalone "$ROM" "$SYMS" private/training
bash private/reference/scripts/firmware "$ROM" private/training private/control board
PC_SAMPLE=1 nu scripts/firmware.nu "$ROM" private/training private/profile board
nu scripts/functions.nu "$ROM" private/training private/game
diff -qr private/training/xtensa private/game/xtensa
nu scripts/firmware.nu "$ROM" private/game private/board board
for r in main alternate;do
  REPLAY_ROWS="compiler/tests/data/$r.inc" nu scripts/run.nu "$ROM" private/game "private/$r"
done
nu scripts/check-replay.nu "$ROM" private
```

## Results

One accepted uninstrumented physical capture per build on the same route. The candidate measured 39.989–39.992 MHz with the 40 MHz configuration. The panel driver, synchronous submission, audio and controls remained enabled. Intentional pacing and optical response are outside the timing interval.

| Completed intervals | Control | Candidate |
| --- | ---: | ---: |
| At most 15 ms | 24,275 | 24,439 |
| Over 15 ms | 2,091 | 1,927 |
| Over guest duration | 1,010 | 850 |
| Mean ms | 9.804 | 9.716 |
| p99 ms | 20.098 | 19.593 |
| Single-slice peak ms | 34.196 | 30.531 |
| Maximum including transitions ms | 145.103 | 144.871 |
| At least 20 ms | 277 | 199 |
| Total time above budget in seconds | 5.272 | 4.613 |
| Application bytes | 2,054,240 | 2,064,416 |

Of the original misses, 1,456 improved and 253 met the target. Of the recoveries, 207 had at least 96 dirty rows. Another 89 frames became late. Oak’s lab went from 569 to 504 misses and the walk to Viridian went from 220 to 224. Instruction bus misses fell 2.27%. One combined trial cannot assign a causal effect to each change or resolve small differences from run-to-run variation.

The worst ordinary frame was still 5,748, with all 144 rows dirty, 1,488 instruction sites and only 0.724 ms of packing. Of 1,927 remaining misses, 1,778 had at least 96 dirty rows. Even zero synchronous packing cost would recover only 273. See bands.csv for this arithmetic upper bound with all other costs fixed. Each band includes its upper endpoint and excludes its lower endpoint. Sample columns always use the separate control profile. All 11 multi-slice intervals still exceeded the target. The longest spanned 13 slices and 201.793 ms of guest time in the opening.

CPU state, memory, graphics and audio replay checks matched at all 99 main and 18 alternate checkpoints. Guest timing boundaries matched on all 26,426 physical slices. Compiler and runtime tests passed including conditional and interior entry paths, bank collisions and tile comparison tails. The hardware test results were unchanged, including nine other-model boot checks outside the DMG target and an inconclusive OAM timing_effect test. These results cover the tested scenarios only.

The simulator speed gates failed. Simulated work rose 0.041% and 0.117% and p99 rose 29.19% and 32.66% for main and alternate respectively. Physical results above are for main only. Keep the reference available and rerun physical checks on different routes before adopting broadly.
