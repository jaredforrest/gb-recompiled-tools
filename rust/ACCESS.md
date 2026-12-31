# CPU and memory on 1,145 persistent slow frames

**Use the combined build for the next comparison.** Deferring graphics synchronization across audio writes delivered most of the improvement. Adding timestamped DIV reads gave the lowest average and the fewest ordinary frames above 20 ms. Audio alone had two fewer consecutive pairs above 20 ms. One run per image leaves the small difference in pairs unresolved.

## InkBoy results

All four runs used Japanese Yellow v1.0, DMG mode, the original panel and I²S pipeline, the first 51 scripted rows and both cores configured at 40 MHz. Clock checks measured 39,991–39,994 kHz. The control is a rebuild of the graphics worker configuration with the same expanded probe list as the candidates. It already parallelizes raster jobs and audio. None of these runs used the speculative video event queue.

| Trace in run order | Mean ms | p99 ms | Under 15 ms / 10,784 | Ordinary >20 ms | Pairs >20 ms | Late slices | Dropped audio blocks |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Graphics only](../benchmarks/floor/access-graphics.trace) | 10.195 | 21.990 | 9,453 | 214 | 46 | 242 | 23 |
| [Audio](../benchmarks/floor/access-audio.trace) | 9.922 | 20.688 | 9,637 | 130 | 14 | 88 | 0 |
| [DIV](../benchmarks/floor/access-div.trace) | 10.121 | 21.817 | 9,473 | 205 | 45 | 229 | 23 |
| [Both](../benchmarks/floor/access-combined.trace) | 9.826 | 20.587 | 9,663 | 122 | 16 | 83 | 0 |

All frames count toward the strict 15 ms target. Ordinary excludes 11 multi-slice transitions. Overlapping pairs include transitions. Late slices use the playout deadline. The combined run exceeded the guest frame budget on 602 frames, down from 847. Panel calls rose from 2,331 to 2,339. The worst ordinary frame still took 40.460 ms. On opening frames 353–412 the mean rose from 15.441 to 15.506 ms and nine frames still exceeded 20 ms. On frames 6,827–10,784 the mean fell from 11.672 to 11.236 ms and the number above 20 ms fell from 101 to 65.

## Fixed selection and CPU costs

We froze the intersection from [eight earlier recordings](BARRIERS.md). Both cores were sampled during all 1,192 slices of those 1,145 frames. The CSVs contain one row per selected slice. Group by frame and sum costs before applying deadlines.

| Slice counts and timing | Selected mean ms | Selected under 15 ms | CPU + memory samples / core 0 | PPU samples | Core 1 interrupt wait |
|---|---:|---:|---:|---:|---:|
| [Graphics](../benchmarks/floor/access-graphics.csv) | 18.761 | 3 | 12,794 / 21,194 | 3,542 | 35.0% |
| [Audio](../benchmarks/floor/access-audio.csv) | 17.650 | 153 | 12,619 / 19,917 | 2,721 | 33.5% |
| [DIV](../benchmarks/floor/access-div.csv) | 18.677 | 11 | 12,656 / 21,093 | 3,489 | 35.1% |
| [Both](../benchmarks/floor/access-combined.csv) | 17.533 | 164 | 12,601 / 19,761 | 2,623 | 33.9% |

The combined build was faster on 996 selected frames with a median paired gain of 0.687 ms. Another 140 frames outside the selection took at least 15 ms. Across all twelve recordings 971 frames consistently exceeded 15 ms.

Core 0 samples in compiled code, CPU helpers and memory changed from 7,689 / 2,436 / 2,669 to 7,686 / 2,460 / 2,455. The generic byte read and write implementations fell from 518 / 409 to 480 / 348 samples. The two busiest compiled bodies in the combined run accounted for 869 and 503 samples. CPU plus memory was a majority on 987 selected frames. The PPU tick routine fell from 1,279 to 727 samples. These are periodic observations by symbol, not instruction counts. Inlined memory operations may be charged to their callers. Core 1 wait counts only esp_cpu_wait_for_intr. Other tasks include display work, and idle time is not necessarily available at the instant core 0 needs help.

The next useful parallelism experiment is to measure how early the audio worker can receive a stable interval before a read or power change forces a join. The combined profile still had 1,113 core 0 samples in audio_job::finish. Independently, target compiled memory and stack helpers in the busiest bodies. Guest instruction order and visibility of interrupts, VRAM and live register reads constrain splitting a single CPU stream.

## Behavior and accuracy

* AUDIO_PREFIX advances pending audio to the guest write strobe using the divider phase at the previous audio cursor. It reuses the guarded command queue and local volume path. The eventual CPU commit charges all dots to DIV and the PPU and only the remaining dots to audio. APU reads and power writes retain synchronization.
* DIV_STAMP samples the high byte of the wrapping divider at the current CPU reservation offset. DIV resets use the regular synchronized path. Existing reservation guards exclude active timers, DMA and other unsafe windows.
* A separate compiled host run counted 19,146 successful audio shortcuts over all 1,145 selected frames, including 7,823 wave-volume writes, and 2,216 DIV reads over 1,026 frames. These are host path counts, independent of the hardware samples.
* Each firmware passed all 51 device checkpoints, including guest state, image, sample, interpreter and HALT accounting. Simulator records and all trace checksums matched expectations. The 84-row compiled host tests found identical pixels, PCM, audio tails and checkpoints. Strict dirty masks differed. The combined build flagged 84,273 unchanged rows versus 124,065 in the control. Neither missed any changed row. ROW_COVERAGE checks every transition against each actual mask and compares the full image and exact changed rows. The default check still requires identical hints. This evidence covers the replay, not every possible cartridge path or the optical response.

## Reproduce

Use Bash at the repository root. Keep private build directories outside the checkout.

```bash
set -euo pipefail
umask 077
work=$(mktemp -d)
d=benchmarks/floor
cargo build --locked
target/debug/gbtools retest --cohort 8 --barrier-frames "$work/selection" \
  "$d/balance-worker.trace" "$d"/event-{graphics,control,short,long}.trace \
  "$d"/barrier-{graphics,short,long}.trace "$d"/access-{graphics,audio,div,combined}.trace
awk '$1 {print NR}' "$work/selection" > "$work/slices"
```

Follow [EVENTS.md](EVENTS.md) for the host flags, toolchains, full training and the 51-row OUT/rows file. From rust use the same private trained cartridge for every image. These options are opt-in. Keep BARRIER_FRAMES, VIDEO_EVENTS, LONG_EVENTS and DEADLINE_JOBS unset.

```bash
build_access() {
  AUDIO_PREFIX=$2 DIV_STAMP=$3 cargo run --locked --manifest-path ../Cargo.toml -- \
    pipeline-build "$ROM" "$TRAIN/game" "$OUT/rows" "$work/slices" "$work/$1" event-control
}
build_access graphics 0 0
build_access audio 1 0
build_access div 0 1
build_access combined 1 1
RUSTFLAGS='--cfg audio_prefix --cfg div_stamp --cfg stream_clock' cargo test --locked --lib
AUDIO_PREFIX=1 DIV_STAMP=1 COMPILED_CART="$TRAIN/game" ROW_COVERAGE=1 \
  nu scripts/check-raster-route.nu "$PWD" "$ROM" compiler/tests/data/yellow-jp-v10.inc
```

For per-slice host counts add ACCESS_PROFILE=1 and use the short rows file. ACCESS lines give one-based row and slice within that row, DIV, audio and NR32 hits. Use scripts/tick-profile.nu with the matching flags before deploying. Follow [PLAYOUT.md](PLAYOUT.md) for authorized backup and restoration. Use gbtools dual-samples with the control trace, candidate trace, matching private board.nm and a private symbol CSV output path. Redirect stdout to the per-slice CSV. Keep raw logs, cartridges, symbols and backups private.
