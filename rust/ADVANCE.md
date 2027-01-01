# Earlier audio, CPU timing guards and internal RAM on InkBoy

Keep the [combined control](ACCESS.md) as the reference. Earlier audio is worth repeating. It recovered 57 deadlines while losing 36 previously on-time frames. The gain of 21 frames is small against the nine-frame difference between two runs of the same control. One run per candidate cannot establish a repeatable improvement.

## Device results

Japanese Yellow v1.0, DMG, scripted rows 1–51, original panel and I²S output. Both cores were configured at 40 MHz. Reported clock samples ranged from 39,984 to 39,993 kHz. Every image ran 10,831 slices representing 10,784 frames. Under 15 ms uses strict inequality. Ordinary excludes 11 multi-slice transitions. Consecutive pairs overlap and include transitions. Late slices use the separate playout deadline.

| Recording in test order | Mean ms | p99 ms | Under 15 ms | Ordinary >20 ms | Pairs >20 ms | Worst ordinary ms | Late slices | App bytes |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [Control](../benchmarks/floor/advance-control.trace) | 9.826 | 20.515 | 9,654 | 123 | 16 | 40.488 | 83 | 2,332,144 |
| [Earlier audio](../benchmarks/floor/advance-audio.trace) | 9.819 | 20.425 | 9,675 | 118 | 15 | 41.031 | 82 | 2,332,128 |
| [RAM and stack](../benchmarks/floor/advance-ram.trace) | 9.880 | 20.457 | 9,634 | 123 | 14 | 40.482 | 92 | 2,333,216 |
| [Register experiment](../benchmarks/floor/advance-registers.trace) | 9.879 | 20.655 | 9,641 | 125 | 13 | 40.737 | 84 | 2,370,352 |
| [All three](../benchmarks/floor/advance-together.trace) | 9.933 | 20.559 | 9,633 | 125 | 15 | 40.762 | 92 | 2,371,392 |

Across these five runs, 1,033 frames missed the strict target every time and 107 exceeded 20 ms every time. All images wrote all 11,063 submitted audio blocks. Earlier audio still had 595 frames above the guest frame period and a 119.948 ms worst transition. These timings measure emulation work. They do not establish display latency or whole-game smoothness.

## Why the extra parallel work had little effect

The fixed sample covers 1,145 frames selected before these tests. Each linked CSV uses the new control as baseline. CPU includes generated code, CPU helpers, memory and bulk memory. Interrupt wait is a sample share on the worker core. It does not measure how much work can safely move there.

| Samples | Mean ms | Under 15 ms | CPU share on core 0 | Core 1 interrupt wait | Instruction misses/frame |
|---|---:|---:|---:|---:|---:|
| [Control](../benchmarks/floor/advance-control.csv) | 17.547 | 161 | 63.9% | 34.0% | 2,257 |
| [Earlier audio](../benchmarks/floor/advance-audio.csv) | 17.542 | 166 | 63.2% | 33.5% | 2,253 |
| [RAM and stack](../benchmarks/floor/advance-ram.csv) | 17.647 | 153 | 63.9% | 34.0% | 2,255 |
| [Register experiment](../benchmarks/floor/advance-registers.csv) | 17.596 | 158 | 63.7% | 33.9% | 2,312 |
| [All three](../benchmarks/floor/advance-together.csv) | 17.697 | 148 | 64.0% | 33.3% | 2,316 |

Earlier audio increased remote audio jobs from 45,973 to 51,860 across the full run. On the selected frames the share of core 0 samples in audio_job::finish went from 5.7% to 5.8%. The CPU still needs ordered results at hardware reads and execution boundaries. Inlining grew the image by 38,208 bytes and coincided with more instruction-cache misses. A useful next test would separate the cost of each hot guard from its code footprint before expanding inlining.

## Accuracy and recovery

All five images matched 51 scalar checkpoints in the simulator and on hardware. Each candidate passed an 84-row compiled host comparison of pixels, changed-row coverage, PCM and checkpoints against the reference cartridge. Two Red routes and Yellow also passed threaded interpreter comparisons including dirty masks. Fresh automatic training reproduced the register variant's generated Rust and assembly byte for byte. These are regression checks against the runtime, not independent verification of original Game Boy behavior. The board emitted the same I²C initialization warning on all five builds. The tests did not verify external controllers or subjective audiovisual quality.

Two independent flash reads matched before installation. After the last run the full 8 MiB matched the backup on chip and the original firmware reported the Games menu.

## What changed

All experiments keep the [previous combined settings](ACCESS.md), including AUDIO_PREFIX and DIV_STAMP. The control reuses the previous board binary. Changes are opt-in and contain no cartridge addresses.

* EARLY_MIX halves the audio stream batch from 16,384 to 8,192 guest ticks and polls the audio queue before the raster queue on the worker core. Reads, write timestamps and ordering still use the existing synchronization protocol. This tests both scheduling changes together.
* FAST_STACK uses a direct internal RAM pointer when the CPU can reserve a complete timed bus access. Stack operations crossing an event still tick and sample each byte separately, including OAM behavior. Only work RAM and high RAM qualify. The mapping is checked again at each fallback strobe.
* OUTLINE_RESIDENT=registers inlines the advance and jump guards at resident entries with at least 4,096 recorded visits. This gives the Xtensa compiler a chance to retain live registers across the guards. Loads and stores stay outlined. This is a change to generated Rust, not a new physical register allocator. The native assembly remained byte-identical. The refreshed memory counts differed from the earlier profile, but the selected code matched after accounting for imports, comments and the timing aliases.

## Reproduce

From the repository root use the selection commands in [ACCESS.md](ACCESS.md) to create the same 1,192 slice IDs. Follow [EVENTS.md](EVENTS.md) for the SDK, environment, normal training directory TRAIN and first 51 replay rows in OUT/rows. Set work to an absolute private directory. From rust run the second training pass before enabling the parallel runtime flags.

```bash
rows="$PWD/compiler/tests/data/yellow-jp-v10.inc"
OUTLINE_RESIDENT=registers WRAM_LIMIT=40 nu scripts/train-resident.nu "$ROM" --auto "$rows" "$work/hot"
export RASTER=1 AUDIO_LATCH=1 EARLY_AUDIO=1 AUDIO_STREAM=1 AUDIO_WORKER=1
export LINE_EVENTS=1 CLIP_JOBS=1 ROW_STREAM=1 PARALLEL_ROWS=1 FUSED_LINES=1
export STREAM_CLOCK=1 LATCHED_STAT=1 IDLE_IRQ=1 EVENT_SPAN=1 AV_COMMANDS=1
export LOCAL_LEVEL=1 WORKER_CLIP=1 AUDIO_PREFIX=1 DIV_STAMP=1
unset VIDEO_EVENTS LONG_EVENTS DEADLINE_JOBS BARRIER_FRAMES
build_trial() (
  set -eu
  export EARLY_MIX=$2 FAST_STACK=$3 COMPILED_CART="$4/game" REFERENCE_CART="$TRAIN/game"
  ROW_COVERAGE=1 nu scripts/check-raster-route.nu "$PWD" "$ROM" "$rows"
  cargo run --locked --manifest-path ../Cargo.toml -- pipeline-build \
    "$ROM" "$COMPILED_CART" "$OUT/rows" "$work/slices" "$work/$1" event-control
  nu scripts/tick-profile.nu "$ROM" "$work/$1/game" "$OUT/rows" "$work/$1-sim"
)
build_trial control 0 0 "$TRAIN"
build_trial audio 1 0 "$TRAIN"
build_trial ram 0 1 "$TRAIN"
build_trial registers 0 0 "$work/hot"
build_trial together 1 1 "$work/hot"
```

Compare all 51 simulator checkpoints with the scalar replay before hardware testing. Follow the [backup and restore procedure](PLAYOUT.md) for authorized temporary installations. Retain the original control if available. Rebuilding with a different toolchain or code layout may change cache performance. Keep cartridge data, generated code, symbols, full serial logs and backups private.

To reanalyze the recordings from the repository root with Bash, use the first eight traces to define the fixed selection.

```bash
d=benchmarks/floor
cargo run --locked -- retest --cohort 8 "$d/balance-worker.trace" \
  "$d"/event-{graphics,control,short,long}.trace "$d"/barrier-{graphics,short,long}.trace \
  "$d"/access-{graphics,audio,div,combined}.trace "$d"/advance-{control,audio,ram,registers,together}.trace
```
