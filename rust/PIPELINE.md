# Repeated dual-core measurements on InkBoy

This experiment runs a static DMG build on the physical ESP32-S3 at 40 MHz per core. The first 51 scripted rows of Yellow JP v1.0 cover 10,831 slices and 10,784 completed frames. Audio processing, I²S, input sampling, pacing and the fast e-paper driver remain enabled. No external controller or live gameplay tail was used. All new variants are opt-in.

## What the profiles revealed

The [earlier PPU worker](PPU_CORE.md) sent only intervals of 4,096 dots or more. In opening slices 364–423, just three out of 63,307 updates qualified. Of those updates 44,981 took at most 24 guest dots and 50,675 began in HBlank. In lab slices 6,872–10,831, HBlank was the sole enabled STAT source at all 257,357 updates. The previous renderer required all STAT sources to be disabled to reuse a batch of full lines.

The new division of work keeps display timing and interrupt decisions on the CPU. The second core receives immutable pixel jobs and audio intervals. It can acquire another group of eight rows while drawing the previous group. A release store publishes completed descriptors. The worker acquires the high-water mark, draws in order and releases the queue. At a barrier the producer can cancel an unclaimed offer, waits for an active consumer, then paints any unpublished or unclaimed tail. The frozen VRAM mirror protects deferred tile reads. The producer falls back to snapshots if a write would invalidate the mirror.

The **stream** build combines this queue with three generic changes.

* During a DMG run, cache eligibility for a quiet clock path. Recheck DMA, serial, timer and speed state on each update. Charge CPU budget, DIV, PPU, interrupt and audio state even on short updates.
* When only HBlank can assert STAT, a bus-free transition to the next plain line can resolve the intervening unobserved edges together. Use the normal transfer completion, interrupt and visible-mode logic at the boundary. Exclude startup, windows, selected objects, VBlank crossings and tracing.
* Inside a single long PPU call, batch interior lines only after IF has already latched the HBlank request and the source has deasserted. No guest access can clear IF in that interval. Leave a full line for exact final timing. An earlier background shortcut failed a host byte comparison. It was excluded from hardware tests. The replacement uses the existing complete-row cache with its dirty decisions.

The **blank** variant additionally handles LY reads and SCX/SCY writes inside a proven HBlank reservation, excluding the early LY edge. It removed only 768 clock updates in the full replay and none from the opening. The resulting timing difference is small relative to variation between runs.

The **idle** variant uses stream without blank. An instruction-level simulator recording showed six recurring clock advances per scanline in an opening frame. It recognizes a fixed-bank HRAM polling loop and guarded interrupt exit by decoding instructions. It checks the live HRAM values, packed and unpacked flags, accumulator, interrupt mask, stack range, timer, DMA, tracing and next observable LCD edge. It only folds the path when the registers already equal the final state. It writes the actual stack bytes, clears the serviced request, charges handler and polling cycles and advances HALT to the next event. The normal scheduler resumes on a changed interrupt, shorter budget or unproven state. This path shares the existing compiled cartridge eligibility guard. It uses no title, symbol, PC or replay position as a selector. Opening clock updates fell to 32,111.

## Board results

Seven new hardware trials ran in this order — stream A, blank A, blank B, stream B, control repeat, idle A and idle B. The first control is the previous matched recording. Both temporary installations ended with full 8 MiB verification and a boot to the original Games menu. The measured core clock readings were 39,987–39,994 kHz. Each capture matched all 51 stage 4 checkpoints and the reference guest slice boundaries.

| Recording | Mean ms | Under 15 ms | Ordinary >20 ms | Adjacent >20 ms | Late slices | Panel calls | Dropped audio blocks |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Control](../benchmarks/floor/latch.trace) | 12.929 | 7,991 | 762 | 281 | 1,306 | 2,404 | 95 |
| [Control repeat](../benchmarks/floor/latch-repeat.trace) | 12.926 | 7,985 | 763 | 282 | 1,302 | 2,407 | 95 |
| [Stream A](../benchmarks/floor/stream-a.trace) | 10.365 | 9,357 | 280 | 98 | 361 | 2,408 | 49 |
| [Stream B](../benchmarks/floor/stream-b.trace) | 10.365 | 9,358 | 279 | 98 | 364 | 2,407 | 49 |
| [Blank A](../benchmarks/floor/blank-a.trace) | 10.361 | 9,347 | 279 | 99 | 351 | 2,408 | 49 |
| [Blank B](../benchmarks/floor/blank-b.trace) | 10.361 | 9,372 | 277 | 97 | 357 | 2,406 | 49 |
| [Idle A](../benchmarks/floor/idle-a.trace) | 10.472 | 9,335 | 232 | 47 | 279 | 2,413 | 22 |
| [Idle B](../benchmarks/floor/idle-b.trace) | 10.473 | 9,341 | 234 | 47 | 278 | 2,409 | 22 |

**Prefer idle for fewer visible stalls.** It traded roughly 0.11 ms of mean work against stream for a reduction in the 99th percentile from 23.64 to about 22.3 ms. Both idle runs exceeded 15 ms on the same 1,419 frames and 20 ms on the same 240 frames including transitions. Eleven multi-slice transitions are excluded only from the ordinary count. Pairs overlap and include transitions. Both idle runs missed 944 individual guest time budgets. The fixed 15 ms target differs from a normal DMG frame period of about 16.74 ms. Late output slices use the existing playback queue with an 18 ms video and 45 ms audio target. Software panel calls do not measure the optical response.

* Opening frames 353–412 averaged 30.61 ms on the repeated control and 16.53 ms in each idle run. Frames over 20 ms fell from 60 to nine. The worst still took about 40.2 ms. Sampled core 1 interrupt wait fell from 76.7% to 47.7–48.1%.
* Lab frames 6,827–10,784 averaged 14.62 ms on the repeated control and 12.11 ms in each idle run. Adjacent pairs over 20 ms fell from 96 to five. Sampled core 1 interrupt wait changed from 38.0% to 35.3–36.5%. In the first idle run, out of 3,150 core 0 samples, 288 were in complete_row, 284 in the hottest compiled body and 232 in audio_job::finish. Reducing waits for audio is worth testing alongside the work that prepares complete rows.

This is a combined pipeline comparison. It cannot assign a fraction of the gain to each individual feature. Two runs cannot establish worst-case bounds. No claim of full-game coverage or measured energy savings follows from these counters.

The host tests compared every pixel, dirty mask, PCM block and audio tail against the previous reference on the full Yellow route and both Red routes. The separate STAT tests compared 19,200 snapshots. An additional synthetic interrupt test compared ordered interpretation with the fused scheduler. Identical results can still share a pre-existing emulation defect.

## Reproduce

Use the environment, private trained IRQ crate, rows and slices in [IRQ.md](IRQ.md) and [FLOOR.md](FLOOR.md). Keep the private crate, cartridge, firmware, symbol dumps and raw serial logs outside version control. The build script makes a separate copy and never accesses the board. From the rust directory run

```bash
set -eu
umask 077
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
for variant in stream blank idle; do
    cargo run --locked --manifest-path ../Cargo.toml -- pipeline-build "$ROM" "$IRQ_GAME" "$OUT/rows" "$OUT/slices" "$OUT/$variant" "$variant"
done
nu scripts/check-stat-stream.nu
RUSTFLAGS='--cfg idle_irq --cfg stream_clock --cfg line_events --cfg latched_stat --cfg fused_lines' \
    cargo test --locked --offline --lib
```

For local host comparisons use the stock source tree in [STREAM.md](STREAM.md) and both locally supplied ROMs. Select one variant at a time. Set both optional flags to zero for stream or use BLANK_BUS alone for blank.

```bash
export AUDIO_LATCH=1 EARLY_AUDIO=1 AUDIO_STREAM=1 AUDIO_WORKER=1 CLIP_JOBS=1
export RASTER=1 LINE_EVENTS=1 ROW_STREAM=1 PARALLEL_ROWS=1 STREAM_CLOCK=1
export LATCHED_STAT=1 FUSED_LINES=1 IDLE_IRQ=1 BLANK_BUS=0 PPU_WINDOW=0 PPU_WORKER=0
nu scripts/check-raster.nu
nu scripts/check-raster-route.nu "$OUT/stock" "$ROM" compiler/tests/data/yellow-jp-v10.inc
for route in main alternate; do
    nu scripts/check-raster-route.nu "$OUT/stock" "$RED" "compiler/tests/data/$route.inc"
done
nu scripts/tick-profile.nu "$ROM" "$OUT/idle/game" "$OUT/rows" "$OUT/ticks"
head -2 "$OUT/rows" >"$OUT/short"
nu scripts/tick-sites.nu "$ROM" "$OUT/idle/game" "$OUT/short" "$OUT/sites" 389
```

The diagnostic SITE records contain PC, dots, scanline, internal mode, mode dots, HBlank length, IME, HALT and compiled ownership. Keep them private. The simulator is used only for attribution and guest correctness. Its elapsed times are not hardware speeds.

From the repository root run

```bash
cargo run --locked -- tick-summary "$OUT/ticks/run/run.log" 1-10831 364-423 6872-10831
dir=benchmarks/floor
cargo run --locked -- retest "$dir"/{latch,latch-repeat,stream-a,stream-b,blank-a,blank-b,idle-a,idle-b}.trace
cargo run --locked -- retest "$dir"/{stream-a,stream-b}.trace --first 353 --last 412
cargo run --locked -- dual-samples "$dir/latch.trace" "$LOG" "$OUT/idle/board.nm" "$OUT/symbols.csv"
```

Use the matching ELF symbol map for each local recording. The [playout procedure](PLAYOUT.md) describes backup and recovery. Each tested configuration used the private trained IRQ cartridge with the original inline CPU window. The measured stream code was built before the optional blank and idle extensions. The measured blank build had its helper inline in the bus module. Idle used the implementation in commit `8e9cec6` before extracting a guard for unit testing. Small changes in code layout affect cache measurements. The public build recipe targets the same configuration and does not promise identical binaries.

The measured idle app was 2,327,104 bytes. The later guard extraction passed all three host route comparisons and the new pipeline-build command produced a 2,327,136 byte app. Only the earlier layout was timed on hardware. To use the measured guard layout in a separate checkout, run the following at repository root before invoking pipeline-build there.

```bash
git worktree add --detach "$OUT/measured" HEAD
git show 8e9cec6:rust/src/guest/scheduler/idle.rs >"$OUT/measured/rust/src/guest/scheduler/idle.rs"
cd "$OUT/measured/rust"
cargo run --locked --manifest-path ../Cargo.toml -- pipeline-build "$ROM" "$IRQ_GAME" "$OUT/rows" "$OUT/slices" "$OUT/measured-idle" idle
```
