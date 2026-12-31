# CPU windows and grayscale scheduling at 40 MHz

Compare with revision `69d906b`. Both images use the original InkBoy drivers and a fixed 40 MHz CPU setting. Scripted input runs from power-on with the same DMG configuration and video and audio deadlines of 18 and 45 ms. The replay work counters cover scripted input only. Driver and slot counters include the 12-second live tail and drain. An available slot can show an unchanged image. Neither the number of slots nor the number of submissions measures visible panel response.

## Reproduce the comparison

From the repository root, run the following against the sanitized captures. Each range is inclusive. The analysis reads the entire recording so that delays carry across scene boundaries. It checks clock readings, CRC, per-row accounting, matching guest cycles and frame markers, equal budgets, and agreement with the reported late count. It aligns the peak delay to the board's measurement to recover the interval before the first sample.

```bash
cd benchmarks/cartridges
cargo run --locked -- playout yellow.trace yellow-window.trace --first 1 --last 12
cargo run --locked -- playout yellow.trace yellow-window.trace --first 36 --last 51
cargo run --locked -- playout yellow.trace yellow-window.trace
cargo run --locked -- playout red.trace red-window.trace
```

For a private build set `GRAY_OVERLAP=1` when invoking `scripts/firmware.nu` with `PLAYOUT=1`. The option is off by default because Red missed deadlines with this combination. Follow [Yellow training](YELLOW.md) and [paced output](PLAYOUT.md). Yellow was retrained with the automatic entry-point selection and 40 WRAM sites. Red reused the preceding generated cartridge with the new CPU window and memory helpers. Both used the same board code. Keep generated sources and flash images private.

## What changed

* CPU windows can run with STAT enabled while respecting the next possible interrupt edge. A pending serviceable interrupt, startup, DMA, timer or serial activity still prevents batching. Once drawing is visible the remaining pixels give a lower bound on time to HBlank. The existing event countdown covers other modes. Each reservation has to fit strictly before the boundary.
* The recompiler recognizes a strided WRAM store loop and a three-byte polling loop with an optional final AND. Neither depends on a cartridge address or scene. The strided loop leaves the terminating branch to normal execution. Polling preserves the optional half-carry flag and the shorter branch exit. Key/value searches update registers once per completed prefix and leave the match or sentinel to ordinary execution.
* Paced output runs the panel at priority 19. The original driver requires strictly lower priority for asynchronous completion. The experiment shares core 0 at priority 1 for the first half of completion and keeps the second worker on core 1. The scan waveform, drive and HOLD sequence, and panel period stay unchanged. PANEL measures wall time inside the update call, including waits and preemption. Calls may include follow-up work. Their duration cannot be attributed solely to SPI.
* These changes ran together. Their individual hardware effects cannot be inferred from this pair of recordings.

## Accuracy checks

All 84 Yellow, 99 Red and 18 alternate Red checkpoints matched in Xtensa simulation. Compared with the preceding simulation, total work changed by −1.38%, +2.55% and +2.73% respectively. Yellow's maximum fell 67.18%, with a 1.35% total work reduction in rows 36–51. Red's simulated 99th percentile rose 52.63% on the main route and 50.48% on the alternate route. Only the main Red route ran on the board.

Host replay pixels, dirty masks and PCM matched the previous revision on all three routes. The 47 runtime, 32 compiler and 40 host tool tests passed. The accuracy runs included 1,048,576 SameBoy comparison steps. ROM results were unchanged with 79 passes and nine other-model boot failures. The extra comparison suite retained 13 audio, four memory timing and eight OAM passes. OAM test 7 remained inconclusive on both engines. Matching these references cannot establish exact equivalence to physical DMG hardware.

## Measured results

Both traces passed CRC checks and matched every host slice's guest cycle count and frame marker. Both boots showed the earlier I²C initialization warning. The board completed 442.335 guest seconds in 442.329 seconds for Red and 313.517 in 313.510 seconds for Yellow. Catch-up makes both averages round to 100%.

| Metric | Red previous | Red experiment | Yellow previous | Yellow experiment |
|---|---:|---:|---:|---:|
| Completed intervals ≤15 ms | 97.26% | 95.64% | 64.42% | 60.31% |
| Single-slice frames >20 ms | 27 | 243 | 1,650 | 2,499 |
| Consecutive pairs >20 ms, all intervals | 0 | 33 | 567 | 1,001 |
| Slices beyond the video deadline | 0 | 128 | 5,294 | 9,591 |
| Peak delay, ms | 11.458 | 95.250 | 2,951.573 | 3,144.260 |
| Dropped audio blocks | 0 | 1 | 315 | 684 |
| Skipped panel opportunities | 2,037 | 1,418 | 2,095 | 1,644 |

Yellow rows 1–12 improved from eight slices above 100 ms to zero. The maximum fell from 193.591 to 54.799 ms, peak delay from 2.952 to 2.259 seconds and late slices from 1,043 to 935. Total work fell only 52 ms. Rows 36–51 got worse. Lab work rose from 62.885 to 64.804 seconds, the maximum from 32.474 to 53.246 ms and late slices from 2,021 to 3,659. The worst cumulative delay was in rows 77–84.

Of the measured display calls, 7,885 of 7,915 for Red and 5,215 of 5,240 for Yellow took longer than one 33.334 ms slot. The longest lasted about 348 ms in each game. Prioritize the previous hardware baseline for play. The next controlled comparison should keep the new CPU windows and turn overlap off. Both flag settings cross-compiled. Only the enabled combination was measured on hardware. The initial Red flag check matched both code sections byte for byte. Final helper extraction for the repository size checks changed the binary. Both enabled rebuilds retained the same section sizes as the hardware images. Red differed in 14 flash text bytes and seven IRAM text bytes. Yellow differed in 12 and seven respectively. Differences include CPU branch targets. The board timings describe the original experiment. The cleaned-up builds were cross-compiled only.
