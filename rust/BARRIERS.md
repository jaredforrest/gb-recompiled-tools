# What ends parallel execution on InkBoy?

**Keep the graphics-only build.** On the 1,176 persistent slow frames the fresh graphics baseline averaged 18.626 ms. Even the shorter event batches spent just 0.151 ms per selected frame spinning at the join. That measurement excludes publication, cache traffic, local rendering and opportunities lost when the CPU commits too early.

## Device benchmark

These three runs used Japanese Yellow v1.0 in DMG mode on the same InkBoy, with I²S, the panel, and the first 51 scripted input rows. Both cores were configured at 40 MHz. Clock readings ranged from 39,988 to 39,994 kHz. The control reused the previous graphics-only binary. Both [event builds](EVENTS.md) carried extra counters, so their timings include profiling overhead. There was one run per image.

| Image | Mean ms | Under 15 ms / 10,784 | Ordinary >20 ms | Adjacent pairs >20 ms | Late slices | Panel calls | Audio drops |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Graphics only](../benchmarks/floor/barrier-graphics.trace) | 10.163 | 9,469 | 211 | 43 | 227 | 2,334 | 23 |
| [2,048 dots](../benchmarks/floor/barrier-short.trace) | 10.409 | 9,436 | 248 | 72 | 288 | 2,220 | 34 |
| [6,144 dots](../benchmarks/floor/barrier-long.trace) | 10.358 | 9,443 | 244 | 73 | 265 | 2,284 | 33 |

The selection is fixed by five prior runs. It includes all 1,223 slices of the 1,176 frames strictly above 15 ms every time. Of those frames, 10, 15 and 10 respectively finished below 15 ms this time. Across all eight recordings, 1,145 frames exceeded 15 ms every time. The strict frame count includes transitions. Ordinary counts exclude 11 multi-slice frames. Adjacent pairs overlap.

## Findings on the fixed selection

The emulation task counted 37,480 nonempty compiled intervals in both profiles. Each interval ended once. A queued ending means the PPU had at least one published record. The worker may have finished already or the CPU may reclaim the work. A busy ending means the CPU actually timed a wait. The wait column sums cycles across the selection divided by 40,000. Each pair below gives short then long.

| Cause | Interval ends | Queued endings | Busy endings | Total wait ms |
|---|---:|---:|---:|---:|
| Audio registers FF10–FF3F | 21,319 | 1,931 / 265 | 815 / 90 | 71.74 / 16.06 |
| DIV reads FF04 | 2,276 | 821 / 688 | 115 / 216 | 27.92 / 42.07 |
| LCD range FF40–FF4B | 5,754 | 18 / 2 | 15 / 1 | 5.26 / 0.42 |
| Memory and remaining I/O | 600 | 0 / 0 | 0 / 0 | 0 / 0 |
| Control flow and timing boundaries | 7,531 | 1,345 / 728 | 521 / 90 | 72.68 / 33.74 |
| Total | 37,480 | 4,115 / 1,683 | 1,466 / 397 | 177.61 / 92.29 |

* Wave volume writes to NR32 (FF1C) ended 7,825 intervals across 431 frames. They forced 1,184 / 145 queued endings and 40.10 / 8.83 ms of waiting. The existing identical-level fast path is still enabled.
* DIV reads ended fewer intervals but accounted for 45.6% of the long profile's wait. RETI was the largest single short-profile wait at 42.30 ms. For long batches no RETI ended an active queue.
* Writes to WY, SCY and SCX ended 3,173 intervals combined. None had a queued prefix. These are early boundaries, so a small wait counter alone cannot tell us how much overlap a different design might gain.
* Mean selected costs were 19.062 / 18.902 ms. Measured spin accounted for only 3.7% / 2.0% of the cumulative excess above 14,999 µs. Removing spin alone cannot meet the target. These aggregates cannot identify the precise savings on any individual frame.
* The separate dual-core sampler covered only 45 of the selected frames. In the graphics control, compiled code, CPU helpers and memory accounted for 457 of 880 core 0 samples, compared with 183 in the PPU. Those samples suggest profiling CPU and memory costs across the full selection next. The register counts alone do not measure how expensive the accesses are.

The next synchronization experiment worth isolating is a DIV read computed at the guest bus timestamp within a safe reservation. Validate counter wrap, timer edges, DIV resets, APU sequencing and interrupt delivery against the synchronized path before enabling it. This diagnostic makes no such timing change.

## Verification and reproduction

All three hardware traces matched reference state, image, sample count, interpreter and HALT accounting at 51 checkpoints. Both simulator runs matched all 51 reference records. Compiled host comparisons matched 461,338,737 bytes per variant across pixels, dirty masks, PCM and checkpoints. The host and simulator exercise the runtime without the board-only counters. Timing checks do not guarantee optical quality, uninterrupted playback or accuracy on untested inputs.

From the repository root in Bash, use a new private output directory. The replay command checks output and guest timing across the logs before exporting one frame ID per slice, or zero outside the selection.

```bash
set -euo pipefail
umask 077
work=$(mktemp -d)
d=benchmarks/floor
cargo build --locked
target/debug/gbtools retest --cohort 5 --barrier-frames "$work/frames" \
  "$d/balance-worker.trace" "$d"/event-{graphics,control,short,long}.trace \
  "$d"/barrier-{graphics,short,long}.trace
for mode in short long
do
  target/debug/gbtools barriers "$d/barrier-$mode.trace" "$work/frames" > "$work/$mode.csv"
done
```

The decoder validates the slice boundaries, frame and slice counts, record order, CRC and global worker totals. Exclude the other-frames row from selected totals. Dots count elapsed guest time in the ending intervals. Frame counts are distinct per reason and can overlap. The firmware checks the selected and remaining sums against global queue epochs and wait cycles. The input map is compiled into the firmware. Keep that exact file because the trace carries its counts, not every ID.

To build, use the trained cartridge, rows, slices and environment from [EVENTS.md](EVENTS.md). Run inside rust with BARRIER_FRAMES set only on the two diagnostic builds.

```bash
for variant in events long-events
do
  BARRIER_FRAMES="$work/frames" cargo run --locked --manifest-path ../Cargo.toml -- \
    pipeline-build "$ROM" "$TRAIN/game" "$OUT/rows" "$OUT/slices" "$work/$variant" "$variant"
done
```

Use the device procedure in [PLAYOUT.md](PLAYOUT.md) only with authorization and a verified backup. Keep private firmware, raw serial logs, symbols and cartridge data outside the repository.
