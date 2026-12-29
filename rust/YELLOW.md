# Replaying Japanese Yellow v1.0 on InkBoy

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
bash scripts/standalone "$ROM" --auto "$OUT/game" "$REPLAY_ROWS"
FRAME_TRACE=1 bash scripts/scalar-replay "$ROM" "$REPLAY_ROWS" >"$OUT/host.probe"
CLIP_JOBS=1 AUDIO_WORKER=0 bash scripts/check-raster-route "$PWD" "$ROM" "$REPLAY_ROWS"
bash scripts/run "$ROM" "$OUT/game" "$OUT/sim"
grep -q '^COMPLETE' "$OUT/sim/run.log"
test "$(grep -c '^R ' "$OUT/host.probe")" = 84
diff -u <(grep '^R ' "$OUT/host.probe") <(grep '^R ' "$OUT/sim/run.log" | tr -d '\r')
RASTER=1 CLIP_JOBS=1 AUDIO_WORKER=0 PLAYOUT=1 bash scripts/firmware "$ROM" "$OUT/game" "$OUT/board" board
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
