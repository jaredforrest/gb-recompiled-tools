# Paired deadlines and two-core sampling on InkBoy

Use the direct-jump configuration from 2b28905 as the control. For all builds follow DENSE_RUNS.md using OUTLINE_RESIDENT=jump for final generation, the same top 40 WRAM sites, rust/priority.patch and 40 MHz raster settings. The input schedule, CPU code, guest clocks, panel and audio processing stay unchanged. The capture covers 26,355 ordinary frames and 11 multi-slice intervals. The three previous uninstrumented captures (wide, stride, weave) all exceeded 20 ms on the 43 selected ordinary frames.

## Replay the analysis

For the original benchmark archive, extract the archive and run the commands alongside the extracted scripts with stable Cargo and Node installed.

```bash
git clone source.bundle tree
bash compare.sh
```

The Rust dual-samples command validates board clocks, complete matching guest boundaries and checksums, then joins the probe to the uninstrumented direct-jump recording. The same CLI validates the new uninstrumented recording independently. The dashboard, selected timings, symbol counts and pair tables regenerate from the supplied telemetry. No cartridge, generated cartridge module or flash image is included.

## Measure again

In a clean worktree set DUAL_SLICES to the absolute path of benchmarks/geometry/dual.slices before running the board build with PC_SAMPLE=1 and RASTER=1. The file lists one-based ordinary slice indices, one per line, in strictly increasing order. Use a fresh worktree without the experimental raster changes for this baseline profile. Use the SDK's xtensa-esp-elf-nm -nSC on the exact firmware ELF and retain the text symbols for attribution. Remove both profiling variables for timing builds. Keep verified duplicate backups before temporary installation. Verify restoration against the full flash and confirm home menu startup.

The two tick hooks sample the interrupted PC at about 1 kHz during selected slices only. Each core has its own fixed buffer in internal memory. The upper bit marks tasks other than the emulation task on core 0 and packing/raster task on core 1. These other tasks include panel, audio and idle time. The mark does not imply idle. Each lane is closed before copying. Export and checksum happen after replay. The decoder rejects incomplete packets, overflow, out-of-order indices and multi-slice selections.

Core 0 draw time covers queued rows processed locally. It excludes line preparation and direct partial rendering. Worker draw time can overlap emulation. Both draw intervals include preemption. Wait includes offer cancellation and the join. Cache counters are shared. Inlined work is attributed to its containing function, and an unknown address cannot be assigned reliably. Treat these samples as clues, not exact cycle attribution. Sampled times are excluded from the speed comparison.

## Deadlines

Each adjacent pair of ordinary frames above 15 ms is counted, including overlapping pairs. The two-frame budget is the sum of both guest durations. A positive excess indicates a loss across that pair. Both late means each frame separately missed its guest budget. End backlog also includes earlier unfinished work. Never add excesses across overlapping pairs. The primary severe threshold is strictly greater than 20 ms. Gap measurements include pacing and reporting and do not measure optical panel latency.

## Board observations on the 43 selected frames

The profiler build came from 1c4f9d9 with the priority patch. To reproduce the precise uninstrumented candidate sources from this experiment, check out **500b17d** and apply its rust/priority.patch. The final checkout already contains the queue change alongside the optional instrumentation, so no additional queue patch is needed. The selected capture used the same generated cartridge module and native assembly as stride.

| Measurement | Observation |
|---|---:|
| Core 0 compiled bodies and CPU helpers | 428 / 911 samples |
| Core 0 PPU | 244 / 911 |
| Core 0 audio | 90 / 911 |
| Core 1 gray plan functions | 506 / 926 |
| Core 1 raster and packing task | 55 / 926 |
| Core 1 wait-for-interrupt instruction | 191 / 926 |
| Mean local draw | 0.526 ms |
| Mean concurrent worker draw | 0.919 ms |
| Mean barrier check and wait | 0.034 ms |
| Mean synchronous packing and submission | 0.556 ms |

The five grayscale symbols are run_range, mask_range, retarget_group, target_range and route_budget. Other panel work is outside this count. Forty frames recorded zero join time. Eleven had no remotely drawn jobs. Within 347 compiled-body samples, 84 were on literal loads (l32r), 59 on narrow 32-bit loads (l32i.n) and 27 on indirect jumps (jx). This is a PC histogram from the instrumented ELF, not a measurement of cache stall cycles.

Frame 5748 took 27.618 ms on stride. Its probe measured 1.277 ms of local queued drawing, no wait, and 0.715 ms of synchronous packing. Even subtracting all three measured intervals from each corresponding baseline frame would leave 27 of the 43 above 20 ms. This optimistic calculation is a diagnostic, not a predicted speedup.

## Worker experiment

The worker can claim a first group after eight jobs, then every sixteen. Twelve extra immutable line keys permit a second non-overlapping background span or a span with a still-live saved key. Pixel data, palette and scroll are captured at guest execution time. Exhaustion uses the existing join and synchronous path. Additional keys are recycled only at a completed barrier. No display driver, frequency, emulated cycle count, audio algorithm or CPU generator was changed by the experiment.

The host compared both routes pixel by pixel, including dirty masks and PCM. Normal and split-transfer modes each passed 9,600 immediate, deferred and parallel snapshots. The Xtensa replays matched all 99 and 18 reference checkpoints. For the focused overflow test, run these commands from rust/ with the candidate.

```bash
rustc --edition 2021 --cfg raster --test tests/window.rs -O -o /tmp/ink-queue-tests
/tmp/ink-queue-tests
```

## Uninstrumented device results

| Metric | Direct jumps (stride) | Earlier handoff (relay) |
|---|---:|---:|
| Ordinary frames above 20 ms | 51 | 42 |
| Adjacent pairs above 20 ms | 0 | 0 |
| Total ordinary excess above 20 ms | 70.745 ms | 53.287 ms |
| Worst ordinary time | 27.618 ms | 26.752 ms |
| Pairs above 15 ms | 51 | 47 |
| Such pairs over combined guest duration | 37 | 27 |
| Both frames missed actual deadlines | 16 | 15 |
| All frames at or below 15 ms | 96.784% | 96.852% |
| Guest frame deadlines missed | 358 | 358 |
| Peak modeled backlog | 15.716 ms | 15.773 ms |

39 of the 43 targets improved and 10 fell to 20 ms or below. Across the whole route 15 recovered and six crossed the threshold in the wrong direction, including one of 5790–5792. Frame 5748 remains the worst ordinary frame. Its pair with 5749 lost 10.788 ms against the combined guest budget. The closest consecutive pair to 20 ms was 8980–8981, with 488 microseconds of margin on the lower of the two times. The eleven multi-slice intervals all exceeded 20 ms in both captures. This is one measurement per configuration and cannot guarantee repeatability or full game coverage.

Both temporary installations were followed by a verified match across all 8 MiB of flash and a home menu boot. The supplied telemetry excludes the cartridge and flash backups.
