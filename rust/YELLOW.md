# Replaying Japanese Yellow v1.0 on InkBoy

See [the four-stage 40 MHz budget experiment](FLOOR.md) for the opening and lab bottlenecks.

See [scene timing](SCENE_TIMING.md) for the latest paired measurements and the optional `GRAY_OVERLAP=1` experiment.

Use a clean boot and the Japanese v1.0 cartridge. Keep your ROM, generated code, firmware, flash images and profiles outside the checkout. The input file contains only button masks and timing. A different revision, language or initial save can take a different path. This is a DMG run without Super Game Boy enhancements.

The route has 84 rows and 18,732 emulation slices. Each row holds a slice count, button mask and repeat period. A zero period holds the mask. The first half of each nonzero period presses it and the second half releases it. Repeating A creates automatic names.

| Rows | Observed scene |
|---|---|
| 1–12 | Intro, names and bedroom |
| 13–26 | Stairs, house exit and walk through Pallet Town |
| 27–35 | Oak catches Pikachu and leads the player to the lab |
| 36–51 | Lab dialogue, rival takes Eevee, player receives Pikachu |
| 52–63 | Rival battle, Thunder Shock, victory and level 6 |
| 64–76 | Pikachu follows the player out of the lab and onto Route 1 |
| 77–84 | Grass, wild Rattata encounter and return to the overworld |

## Reproduce from the cartridge

From the rust directory use the build environment described in [PLAYOUT.md](PLAYOUT.md). Set ROM to the absolute cartridge path and OUT to a new private directory. Set QEMU, ESP_RUST and INK_DRIVERS as in the existing build. Use a fresh shell without prior experiment flags.

```bash
set -euo pipefail
umask 077
mkdir "$OUT"
export REPLAY_ROWS="$PWD/compiler/tests/data/yellow-jp-v10.inc"
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
export OUTLINE_RESIDENT=jump WRAM_FUSION=1 FUNCTION_MODE=resident
unset WRAM_PROFILE WRAM_LIMIT RASTER CLIP_JOBS PLAYOUT
nu scripts/standalone.nu "$ROM" --auto "$OUT/game" "$REPLAY_ROWS"
FRAME_TRACE=1 nu scripts/scalar-replay.nu "$ROM" "$REPLAY_ROWS" >"$OUT/host.probe"
CLIP_JOBS=1 AUDIO_WORKER=0 nu scripts/check-raster-route.nu "$PWD" "$ROM" "$REPLAY_ROWS"
nu scripts/run.nu "$ROM" "$OUT/game" "$OUT/sim"
grep -q '^COMPLETE' "$OUT/sim/run.log"
test "$(grep -c '^R ' "$OUT/host.probe")" = 84
diff -u <(grep '^R ' "$OUT/host.probe") <(grep '^R ' "$OUT/sim/run.log" | tr -d '\r')
RASTER=1 CLIP_JOBS=1 AUDIO_WORKER=0 PLAYOUT=1 nu scripts/firmware.nu "$ROM" "$OUT/game" "$OUT/board" board
```

The commands stop at a cross-build. The 40 MHz board test uses a flash-mapped cartridge, the original drivers and the same 18 ms video and 45 ms audio scheduling targets as Red. See [PLAYOUT.md](PLAYOUT.md) for backup and restoration requirements.

The optional `--auto` mode uses observed entry and interrupt vectors and observed direct call targets. Calls from the fixed region into an unknown switchable bank cannot identify a specific bank. The compiler keeps its existing fallback for unresolved code. The measured build used 568 function groups and 47 native regions. Red retains its existing trained build, including its own WRAM profile. Treat these as two gameplay workloads with different compilation coverage.

The scalar and threaded host checks compare pixel, dirty-mask and audio streams. The simulated Xtensa run compares timing, state and audio at each row boundary. The board reports frame timing, driver activity and panel scheduling. Those checks cannot exclude a bug shared by the reference and generated code or establish physical pixel response time.

## Paired board measurement

The stock display and audio drivers ran on the same InkBoy at 40 MHz with the revised panel scheduling. Each run included a 12 second live-input tail. Trace times below cover the scripted part only. Audio and display counters include the live tail and drain.

| Measurement | Red | Yellow |
|---|---:|---:|
| Scripted slices | 26,426 | 18,732 |
| Completed frame intervals | 26,366 | 18,664 |
| Guest seconds | 442.335 | 313.517 |
| Seconds through last completion | 442.330 | 473.400 |
| Effective speed | 100.00% | 66.23% |
| Mean work per frame | 9.256 ms | 25.014 ms |
| Frames at or below 15 ms | 96.12% | 50.61% |
| Single-slice frames over 20 ms | 48 | 4,837 |
| Adjacent pairs over 20 ms across all frames | 0 | 3,071 |
| Scripted slices past buffered deadline | 0 | 18,375 |
| Audio blocks dropped / submitted | 0 / 27,730 | 1,505 / 19,937 |
| Panel wake slots skipped / scheduled | 2,034 / 13,632 | 1,918 / 14,564 |

Both traces passed CRC and matched the scalar cycle and frame completion sequence for every slice. The Red times differ by less than a frame because the measurement ends at completion before the last pacing wait. Panel wake counts include unchanged images. A timely wake can still find no new frame ready. Both boots logged the same I2C initialization warning seen on the prior Red benchmark.

A separate interpreter probe identified 236 Yellow slices executing the repeated channel 3 volume write loop. Those slices used 72.695 seconds of work on the board, with a median of 313.74 ms. The other slices still used 394.159 seconds, exceeding the entire 313.517 second guest budget. The association does not isolate the cost of the APU from CPU dispatch, synchronization or memory access. The lab and starter sequence alone took 105.76 seconds for 66.29 guest seconds without that loop. Preserve timed I/O and verify the output stream when optimizing both paths.

## Training with the optimized runtime

The new workflow derives code boundaries, counts guarded work-RAM accesses in a private Xtensa simulator image and checks both simulator runs against an interpreter replay. The final image contains no counters. The generated code keeps the normal checks on the active RAM bank, address range and available time before a device event. A fresh profile is important when the runtime changes because the number of times a reservation succeeds can change.

In the same environment as above, set OUT to a new private directory and run from rust/. The log can be followed with `tail -f "$OUT/counts/run.log"` and then `tail -f "$OUT/verify/run.log"`.

```bash
set -euo pipefail
umask 077
export REPLAY_ROWS="$PWD/compiler/tests/data/yellow-jp-v10.inc"
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
WRAM_LIMIT=40 nu scripts/train-resident.nu "$ROM" --auto "$REPLAY_ROWS" "$OUT"
RASTER=1 CLIP_JOBS=1 AUDIO_WORKER=0 PLAYOUT=1 nu scripts/firmware.nu "$ROM" "$OUT/game" "$OUT/board" board
```

Use a matching symbol file in place of `--auto` when one is available. Automatic discovery still needs an appropriate training route. Input and generated files must stay private. The build neither connects to a board nor writes flash.

To compare with a previously verified run, set BASE to its uninstrumented simulator log. Use the same QEMU build and flags for both images.

```bash
rustc --edition 2021 scripts/check.rs -o "$OUT/check"
"$OUT/check" "$BASE" "$OUT/verify/run.log"
"$OUT/check" "$BASE" "$OUT/verify/run.log" --ranges >"$OUT/windows.csv"
```

The checker rejects missing trace rows and mismatched checkpoints. Counters from the instrumented pass include measurement overhead and must be excluded. Simulator work is useful for ranking changes. Actual delivery deadlines, cache stalls, I²S drops and e-paper service intervals require a new InkBoy run.

## Optimized paired results at 40 MHz

The [four captures](../benchmarks/cartridges/) contain timing counters only. Compare each game with its own earlier replay. The optimized Red build reused its previous generated cartridge. Yellow used the symbol-free training command above, which selected 40 of 343 guarded WRAM sequences. These accounted for 667,684 of 751,756 observed hits. The two applications occupied 2,284,992 and 2,312,400 bytes respectively. Both application and bootloader configurations passed the 40 MHz audit. The board reported 39,983–39,992 kHz across the two runs. The original flash was verified and the home menu returned after testing.

| Metric | Red before | Red after | Yellow before | Yellow after |
|---|---:|---:|---:|---:|
| Guest seconds | 442.335 | 442.335 | 313.517 | 313.517 |
| Elapsed through last completion (s) | 442.330 | 442.329 | 473.400 | 313.510 |
| Effective speed | 100% | 100% | 66.23% | 100% |
| Work per frame (ms) | 9.256 | 8.659 | 25.014 | 14.274 |
| Frames at or below 15 ms | 96.12% | 97.26% | 50.61% | 64.42% |
| Ordinary frames over 20 ms | 48 | 27 | 4,837 | 1,650 |
| Consecutive pairs over 20 ms | 0 | 0 | 3,071 | 567 |
| Worst ordinary frame (ms) | 27.021 | 24.687 | 327.994 | 193.591 |
| Missed buffered slice deadlines | 0 | 0 | 18,375 | 5,294 |
| Peak lag (ms) | 16.671 | 11.458 | 160,102.112 | 2,951.573 |
| Dropped audio blocks | 0 | 0 | 1,505 | 315 |
| Skipped panel slots | 2,034 | 2,037 | 1,918 | 2,095 |
| Total panel slots | 13,632 | 13,632 | 14,564 | 9,768 |

Time spent catching up is included. The scheduler can finish on time despite perceptible pauses. All eight Yellow slices above 100 ms occurred in the opening at indices 364, 416 and 419–424. The lab and starter scene had 2,021 late slices even though the scene took 66.426 seconds for 66.294 seconds of gameplay. The [scene CSV](../benchmarks/cartridges/yellow-scenes.csv) reports slice costs. To reproduce the late counts, accumulate completion gaps and subtract cumulative guest dots converted to whole microseconds. Align the maximum with the measured PLAYOUT peak to account for the interval before the first timing sample (30 µs on Yellow). The count above 18,000 µs reproduces the board counter exactly.

### Changes and checks

* A masked interrupt no longer forces device updates on every CPU instruction. EI, RETI, HALT, pending DMA and timer events retain synchronization barriers.
* Controller polling reads the current input latch in reserved CPU windows. Identical active NR32 writes can leave the audio interval pending. Changed writes keep their timed bus strobe. The wave channel accounts separately for its first latched period and subsequent reloads. Muted or constant waveforms can advance without emitting redundant mixer deltas.
* Across the 236 Yellow slices identified by the reference volume loop, measured work fell from 72.695 to 5.441 seconds. The other 18,496 slices fell from 394.159 to 260.974 seconds. These are associations across the combined build. They do not isolate the cost of a single change.
* The uninstrumented Xtensa runs matched 84 Yellow and 99 plus 18 Red checkpoints. Simulated total work fell 46.06%, 8.68% and 8.24% respectively. The alternate Red route's peak increased 2.28%, so its strict performance comparison reported a regression. That route was tested in simulation only.
* All three host routes matched the previous revision's pixels, dirty masks and PCM. Both board traces passed CRC and matched the host cycle and frame completion sequence. There were 47 runtime and 32 compiler test passes, 79 passing DMG and Blargg ROM results and 1,048,576 randomized SameBoy comparison steps. Nine boot variants for other models still fail. The additional device suite recorded 13 audio, four memory timing and eight OAM passes. OAM timing-effect test 7 produced no result in both engines, leaving that suite incomplete. Both boots retained the prior I²C initialization warning.

## Export replay-derived code symbols

From the rust directory, use an absolute ROM path and a private OUT directory. Use the same cartridge revision and replay for each comparison.

```bash
set -euo pipefail
umask 077
rows=compiler/tests/data/yellow-jp-v10.inc
nu scripts/profile.nu "$ROM" "$rows" "$OUT/profile"
sites="$OUT/profile/sites.txt"
sym="$OUT/entries.sym"
echo "; ROM SHA256 $(cat "$OUT/profile/rom.sha256")" >"$sym"
nu scripts/tool.nu symbols "$ROM" "$sites" >>"$sym"
nu scripts/tool.nu discover "$ROM" --auto "$OUT/auto.map" "$sites"
nu scripts/tool.nu discover "$ROM" "$sym" "$OUT/explicit.map" "$sites"
cmp "$OUT/auto.map" "$OUT/explicit.map"
```

The labels encode bank and address. They preserve the entry points inferred by automatic discovery. The digest comment is informational. Check it against your ROM before reuse. Pass the resulting file in place of `--auto` to `scripts/train-resident.nu`. Keep data and local branch labels out of this input because each ROM label creates a function boundary.

The Japanese v1.0 replay yielded 561 labels and 568 function groups after profile augmentation. The generated cartridge Rust and Xtensa assembly matched the automatic build byte for byte with the same WRAM profile. The map covered 20,524 of 20,532 distinct observed ROM instruction addresses. The eight remaining addresses all used opcode 08 (store SP to an absolute address). They accounted for 15,723 of 62,462,825 observed ROM instruction executions. Map membership does not measure native execution time, fallback cycles or coverage of unplayed routes.
