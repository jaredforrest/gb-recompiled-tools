# Timestamped display events on InkBoy

## Experiment

Japanese Yellow v1.0 in DMG mode, with both ESP32-S3 cores configured at 40 MHz, the panel pipeline, I²S and scripted input. The first 51 replay rows cover 10,831 emulation slices and 10,784 guest frames. This is a test of that route. It cannot certify a whole cartridge or the physical panel response.

The first control reuses the exact [graphics worker image](BALANCE.md). The second uses the current CPU window with events off. Both have the same symbol map and size. The executable sections differ in seven bytes within s3_window. Both controls already use parallel audio and graphics. The new stream moves some of the PPU clock and LCD writes to that same worker.

## Hardware results

**Keep the graphics-only baseline.** Neither event interval reached the target. There was one new run per image. The previous recording of the same graphics-only image reached 9,477 frames below 15 ms. Its eight-frame variation exceeds the seven-frame difference between the new baseline and long events. Both event builds had more consecutive slow frames and more audio block drops.

| Image in test order | Mean ms | p99 ms | Strictly under 15 ms | Ordinary >20 ms | Adjacent pairs >20 ms | Late slices | Panel calls | Audio blocks dropped |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [Graphics only](../benchmarks/floor/event-graphics.trace) | 10.161 | 21.985 | 9,469 | 213 | 45 | 228 | 2,332 | 22 |
| [Rebuilt control](../benchmarks/floor/event-control.trace) | 10.151 | 21.950 | 9,468 | 204 | 43 | 228 | 2,330 | 21 |
| [2,048 dots](../benchmarks/floor/event-short.trace) | 10.377 | 22.049 | 9,427 | 231 | 70 | 292 | 2,228 | 33 |
| [6,144 dots](../benchmarks/floor/event-long.trace) | 10.302 | 22.200 | 9,462 | 233 | 68 | 261 | 2,288 | 31 |

The strict count includes the 11 multi-slice transitions. Ordinary frames exclude those transitions. Pairs overlap and include transitions. The worst ordinary frames were 40.611, 40.602, 41.795 and 41.836 ms respectively. The native Game Boy frame period is about 16.74 ms. The counts over that period were 821, 818, 891 and 841.

On 1,289 frames above 15 ms in both the earlier graphics recording and this session's exact control, short events brought 59 below 15 ms but had 127 misses outside that group. Long events brought 69 below with 102 misses outside. The rebuilt control brought 27 below with 54 misses outside. Across all five recordings 1,176 frames exceeded 15 ms every time.

### Why the extra worker activity did not pay off

| Interval | Remote records | Local records | Remote dots | Reservations used | LCD writes | CPU wait for busy queue |
|---|---:|---:|---:|---:|---:|---:|
| Short | 64,409 | 1,736 | 133,035,423 | 20,245 | 8 | 807.1 ms |
| Long | 15,069 | 185 | 91,982,561 | 6,775 | 8 | 270.5 ms |

Wait is accumulated over the entire replay at 40,000 cycles per ms. It excludes publishing, cache effects and work reclaimed by the producer. Most records moved the clock alone. Across 275 lab probes, core 1 interrupt-wait samples fell from 30.1% on graphics only to 23.3% short and 28.1% long. Core 0 PPU samples per probe fell from 2.55 to 2.09 and 2.21, but CPU and memory samples rose from 5.64 to 5.92 and 6.00. These are sampled costs, not a breakdown of every stall. A useful next experiment would measure which barriers end reservations on the consistently slow frames before expanding the queue.

### Accuracy checks

All 51 device checkpoints matched on state, image, sample count, interpreter and HALT accounting. Both trace checksums and slice order were validated per run. Host comparisons with the generated cartridge matched the graphics-only configuration on 461,338,737 bytes each, including every pixel, dirty mask, PCM block and audio tail across the full 84-row replay. A separate compiled comparison of scalar versus graphics-only execution on the first 51 rows found 347 slices with different conservative dirty flags. Neither missed a changed row. Pixels, PCM, tails and checkpoints matched. Playback drops in the table are downstream of sample generation and can be audible.

Recompute from the repository root with the two graphics recordings first to select the persistent misses.

```bash
dir=benchmarks/floor
cargo run --offline --locked -- retest --cohort 2 "$dir/balance-worker.trace" \
  "$dir"/event-{graphics,control,short,long}.trace
```

## Protocol

* During a compiled CPU reservation the producer can publish 32 ordered records. Each holds start and end timestamps in wrapping guest cycles plus an optional register write. A release operation makes an immutable prefix available. The worker acquires ownership and advances the existing PPU to each timestamp before applying that write.
* An advance becomes eligible after 2,048 or 6,144 dots with more than half that interval left in the reservation. Round down to the previous line boundary to avoid artificial mid-draw splits. Writes to scrolling, window position and DMG palettes retain their exact bus timestamps. The earlier unrounded prototype failed a compiled replay comparison and was excluded from hardware tests.
* The queue stays inside the existing interrupt and bus safety window. DMA, LCD startup, VBlank and direct VRAM windows exclude publication. STAT requests from the worker are latched until the CPU joins. Reads of LCD or interrupt state, other device writes and reservation boundaries commit the queue. An unclaimed suffix runs locally. Only the consumed prefix advances the PPU sync cursor. Timers and the CPU remain on the emulation core.
* The worker finishes any outstanding raster batch before relinquishing PPU ownership. Audio retains the prior guarded queue. No guest frame, dot or sample is deliberately skipped by these options.

## Reproduce

From rust, set up the toolchains, ROM, TRAIN and OUT as in [ARCHITECTURE.md](ARCHITECTURE.md). Use a fresh private directory and train on the full route. Keep the benchmark rows and probe indices from [FLOOR.md](FLOOR.md) separate. For the historical control use revision 32d52e6 and its worker-clip build as described in [BALANCE.md](BALANCE.md). Use the same trained cartridge for the following variants.

```bash
set -euo pipefail
umask 077
unset PERSIST_NATIVE WHOLE_NATIVE REGISTER_PATHS VIDEO_EVENTS LONG_EVENTS
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
for variant in event-control events long-events
do
  cargo run --locked --manifest-path ../Cargo.toml -- pipeline-build \
    "$ROM" "$TRAIN/game" "$OUT/rows" "$OUT/slices" "$OUT/$variant" "$variant"
done
cargo test --locked --test video_events
RUSTFLAGS='--cfg long_events' cargo test --locked --test video_events
nu scripts/check-stat-stream.nu
```

Use the same host feature flags on both sides of the compiled comparison. COMPILED_CART verifies the cartridge digest and loads its generated Rust module into two disposable host builds. Only the candidate enables video events. The default check without COMPILED_CART still compares against a scalar interpreter. Neither host path executes native Xtensa assembly.

```bash
export RASTER=1 AUDIO_LATCH=1 EARLY_AUDIO=1 AUDIO_STREAM=1 AUDIO_WORKER=1
export LINE_EVENTS=1 CLIP_JOBS=1 ROW_STREAM=1 PARALLEL_ROWS=1 FUSED_LINES=1
export STREAM_CLOCK=1 LATCHED_STAT=1 IDLE_IRQ=1 EVENT_SPAN=1 AV_COMMANDS=1
export LOCAL_LEVEL=1 WORKER_CLIP=1 VIDEO_EVENTS=1
for long in 0 1
do
  LONG_EVENTS=$long COMPILED_CART="$TRAIN/game" nu scripts/check-raster-route.nu \
    "$PWD" "$ROM" compiler/tests/data/yellow-jp-v10.inc
done
```

Before flashing, compare the 51 records and completion marker from scripts/tick-profile.nu using each build's game directory and the matching feature flags. Use the verified backup, temporary installation and full restoration process in [PLAYOUT.md](PLAYOUT.md) with explicit device authorization. Keep the cartridge, generated code, symbol maps, private serial logs, firmware and backup images outside version control.
