# Event-driven HALT and DMG interrupt entry

See [parallel scanline preparation](PARALLEL_ROWS.md) for the worker experiment.

This follow-up to the [four-stage experiment](FLOOR.md) changes the runtime for all DMG cartridges. It uses no game addresses, replay positions or cartridge identities.

* When only HBlank can raise STAT, the halted CPU can pass through OAM and the earliest possible transfer without polling each mode. The lower bound includes fine scroll. A window or sprite stall can push the actual interrupt later. The normal PPU still advances through every mode. The scheduler respects shorter run budgets and stops before VBlank.
* The compiled Rust interrupt helper combines the five clock advances into one 20-dot advance only when both stack writes land in ordinary contiguous WRAM, the PPU is inside a stable mode and other event sources are quiet. This retains the PC push, interrupt priority, flag clear and vector selection. The original split bus path handles aliases, including writes to IE and IF, and cases where a device could change priority. The guest handler and RETI still execute normally.

An experimental early scanline render changed a replay byte and was discarded before testing on hardware.

## Reproduction

Use the private trained crate, environment, rows and slice list from [FLOOR.md](FLOOR.md). To isolate the change, the experiment reused the previous generated crate with its original inlined CPU window calculation. The repository version factors that calculation into a helper. From the rust directory, with GAME pointing to the same prior private crate and OUT a private scratch directory, run

```bash
set -eu
cp -r "$GAME" "$OUT/candidate"
dest="$OUT/candidate/src/guest"
cp src/guest/{scheduler,interrupts}.rs "$dest/"
cp src/guest/scheduler/{edges,edge_tests,halt}.rs "$dest/scheduler/"
export REPLAY_ROWS="$OUT/rows" DUAL_SLICES="$OUT/slices"
export PC_SAMPLE=1 RASTER=1 CLIP_JOBS=1 PLAYOUT=1 AUDIO_WORKER=0 GRAY_OVERLAP=0
FLOOR_STAGE=4 nu scripts/firmware.nu "$ROM" "$OUT/candidate" "$OUT/board" board
nu scripts/event-count.nu "$ROM" "$OUT/candidate" "$OUT/rows" "$OUT/events"
```

Event counts come from a separate instrumented Xtensa simulation. Wall times come from the physical board with both cores, timed sound and the e-paper driver active. To recheck the published captures from the repository root, run

```bash
cd benchmarks/floor
cargo run --locked -- floor 1.trace 2.trace 3.trace irq.trace
cargo run --locked -- playout 4.trace irq.trace
```

## Verification

The HALT test sweeps all OAM and representative 204-dot HBlank positions with each fine scroll offset. The entry test compares the fast and ordered paths across all five-bit IE/IF pairs with pending requests. The host comparisons matched complete pixel, dirty mask and PCM streams for the full Yellow route and both Red routes. The accuracy checks matched the previous results, including 1,048,576 differential CPU steps, 79 passing ROM checks and nine known other-model boot failures. The separate sound, memory and OAM tests passed 13, four and eight respectively. OAM test 7 remained inconclusive in both engines. These comparisons cannot rule out shared emulator defects.

The [event counts](../benchmarks/floor/irq-events.csv) for opening frames 353–412 showed the same 8,405 STAT entries and 3,480 interpreter fetches. HALT waits fell from 47,634 to 8,239, hardware ticks from 144,792 to 63,307 and synchronization calls from 143,974 to 62,489. The lab had zero STAT entries in both builds. Its synchronization calls fell from 267,192 to 246,392.

## Physical results at 40 MHz

The [new recording](../benchmarks/floor/irq.trace) uses the same 51-row route as the [previous full build](../benchmarks/floor/4.trace). Clock probes reported 39,990–39,993 kHz. The application used 2,318,544 bytes. Both CRC checks passed. All 10,831 guest slice lengths and frame markers agreed with the host. All 51 state, pixel, sample-count, interpreter and HALT checkpoints matched the previous board run. The original flash was verified after restoration and booted to Games.

| Metric | Previous | Event-driven |
|---|---:|---:|
| Strictly below 15 ms out of 10,784 | 6,975 | 7,039 |
| Over 15 ms | 3,808 | 3,744 |
| Above actual guest interval | 2,100 | 2,079 |
| Mean | 14.133 ms | 13.988 ms |
| P99 | 27.244 ms | 27.185 ms |
| Worst single-slice frame | 53.853 ms | 44.845 ms |
| Longest multi-slice interval | 134.165 ms | 134.110 ms |
| Single-slice frames over 20 ms | 875 | 858 |
| Adjacent pairs both over 20 ms, all intervals | 287 | 290 |
| Opening mean, frames 353–412 | 48.446 ms | 31.083 ms |
| Lab mean, frames 6,827–10,784 | 15.707 ms | 15.665 ms |
| Late slices | 3,327 | 2,873 |
| Peak delay | 2,075.975 ms | 991.930 ms |
| Dropped audio blocks | 194 | 125 |
| Skipped panel slots | 1,230 | 1,236 |

Each run had one interval exactly at 15 ms. Work sums all slices up to each guest frame marker. The panel and speaker run asynchronously. Matching internal audio and pixels does not ensure that every block or image reached the player.

The opening improved on every measured frame, yet even the fastest took 27.075 ms. The median paired saving there was 18.123 ms. With one recording per build and profiling enabled, small differences elsewhere need repeat measurements. No improvement in consecutive severe stalls was established.

In the opening, core 0 timing code took 29.0% of samples, PPU 26.4% and CPU plus memory 31.6%. Even removing the entire measured timing share would leave roughly 22 ms on average. The next experiment should measure how much scanline preparation can run on core 1 while core 0 executes the interrupt handler, with ordered snapshots for register and VRAM writes. Core 1 was waiting on 80.4% of opening samples and 49.1% of lab samples. The lab had only 4.3% timing samples and 37.5% PPU samples. Overlap must preserve mid-line effects and be tested against full image streams.
