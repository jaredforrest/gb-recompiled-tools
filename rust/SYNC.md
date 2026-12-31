# DMG synchronization and tile fragments at 40 MHz

This experiment builds on the combined repository at 09341dd. The prior on-device recording is geom.trace from the tested a7a22dc renderer. Its guest runtime, compiler and firmware sources match the control used here. Both recordings use the same ROM, two physical cores, 55 native regions, raster worker, producer-side audio, input route and original InkBoy drivers. The generated Rust cartridge and assembly matched byte for byte. The application grew from 2,078,064 to 2,078,144 bytes.

## Implementation

* The compiled CPU can reserve time up to the next VBlank using the elapsed part of the current line. A normal DMG line spends 80 dots in OAM search and distributes the other 376 across drawing and HBlank. During HBlank the runtime uses its actual remaining duration. An instruction must fit strictly inside the reservation. Existing timer, interrupt, DMA, tracing, register access and slice limits remain in force.
* A CPU update crossing the early OAM edges can advance both together if STAT interrupts and tracing are off. The display startup delay is consumed up to the CPU endpoint, updating visible mode after dot three. Smaller updates still expose the intermediate states.
* Aligned four- and eight-pixel fragments use word transfers. Byte copies cover the remaining edges. Writes never extend past the sampled range. This keeps the parallel renderer free to own adjacent pixels.
* A test-only mutex serializes tests that write global video caches. A parallel run previously failed a tile alignment comparison when another test replaced the cache. The lock has no firmware cost.

## Reproduce the results

Extract the archive into a new directory and run the following using Git, Python 3.11+ and Node.js. The bundle points to a detached snapshot. A successful comparison can still fail the last command, which enforces the requested deadline on every interval.

```bash
git clone source.bundle project
ln -s project/rust src
python3 analyze.py
node check.js
python3 src/scripts/cache_windows.py geom.trace pulse.trace >windows.csv
python3 src/scripts/deadlines.py geom.trace pulse.trace --probe host.probe --require-all >strict.csv
```

Open index.html for the frame explorer. The target group is the intersection of all misses in the six earlier recordings, fixed before examining the new run. groups.csv also covers the full set of 1,544 previous misses. The partial-call groups use the prior compiled simulator probe in compiled.csv as a workload indicator. The probe counts calls to dmg_pixels of all lengths. It cannot time the hardware or determine the benefit of each change independently. Dirty rows come from the matching host run.

Times include synchronous packing and display submission. Deliberate pacing, subsequent e-paper settling and the final live control trial are excluded. The 15 ms test counts all 26,366 completed intervals including eleven multi-slice LCD transitions. Guest deadlines use the actual number of dots for each interval. One physical pass per build gives no estimate of run-to-run variance.

## Rebuild privately

From project/rust follow GEOMETRY.md for the absolute SDK, driver and private input paths, build flags and firmware commands. Set the control worktree to a7a22dc and the trainer to 3d12a1c. The benchmark kept AUDIO_WORKER=0. The original ROM, generated code, symbols, firmware images, drivers and flash backups are excluded. Verify two complete backups and the device identity before any temporary install. Verify restoration across all 8 MiB and check that the original home menu starts.

The focused commands below assume private/control was created as described above.

```bash
cargo test --locked --offline
cargo test --locked --offline --manifest-path compiler/Cargo.toml
nu scripts/check-fetch.nu private/control
nu scripts/check-raster.nu
for r in main alternate; do
  AUDIO_WORKER=0 nu scripts/check-raster-route.nu private/control "$ROM" "compiler/tests/data/$r.inc"
done
```

The synchronization tests exercise the VBlank reservation at 9,120 dot positions, short updates around OAM and drawing startup, palette writes and 144 fragment alignment and length combinations. All four 9,600-snapshot suites matched the previous renderer. Both host routes matched every pixel, dirty mask, PCM byte and checkpoint. The independent cartridge and hardware logs were unchanged, including nine boot failures for other models and an inconclusive OAM timing_effect diagnostic. Coverage is limited to the tested inputs.

## Simulator and device checks

All 99 main and 18 alternate Xtensa checkpoints matched both the earlier firmware simulation and host replay. Simulator work fell 2.452% on the main route and 3.727% on the alternate. The corresponding workload rose 0.702% on the 1,544 previous misses and 1.831% on the 1,250 persistent misses. Simulation uses local rendering and does not predict flash stalls, real core contention or timing in microseconds.

The original audio driver checks for an existing I²C bus and creates one if none exists. The board log showed the same two uninitialized-port messages on both builds. Audio setup assertions passed. The device benchmark does not measure speaker output, I²S underruns or optical panel response.

## Measured results

| Metric | Control | Candidate |
|---|---:|---:|
| At most 15 ms | 24,822 (94.144%) | 24,911 (94.482%) |
| Above 15 ms | 1,544 | 1,455 |
| Above the guest deadline | 651 | 606 |
| Mean | 9.582 ms | 9.429 ms |
| 99th percentile | 18.813 ms | 18.560 ms |
| Worst single-slice frame | 30.666 ms | 27.858 ms |
| Worst completed interval | 83.494 ms | 83.545 ms |
| Lab misses | 434 | 417 |

187 prior misses recovered and 98 new misses appeared. Of 1,250 intervals over 15 ms in all six prior captures, 810 ran faster and 45 recovered. The worst ordinary frame remains 5748 in the lab. The maximum completed interval at frame 2 spans 13 slices.

In the 5,354 frames with at least 32 calls to the partial renderer in the prior simulator probe, the median saving was 710 microseconds. Misses fell from 585 to 517 there and from 959 to 938 elsewhere. This descriptive grouping was chosen for analysis. The comparison measures the combined build and cannot isolate the effect of individual changes. The hardware reported 4,269 panel updates by the end of the script. Changes in asynchronous update count are possible even with identical host pixels.

## Compare from the combined repository

From the repository root, the Rust tools can read the two included captures directly. Use the archive instructions above only with the standalone results archive.

```bash
cd benchmarks/geometry
cargo run --locked -- deadlines geom.trace pulse.trace --probe host.probe >paired-sync.csv
```
