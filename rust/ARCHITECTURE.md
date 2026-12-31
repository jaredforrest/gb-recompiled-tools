# Dual-core scheduling and code generation at 40 MHz

These are opt-in comparisons against [the idle IRQ build](PIPELINE.md). Each recording covers the same first 51 rows of the Japanese Yellow v1.0 DMG replay. Both cores ran at a configured 40 MHz with radios off. Board buttons and scripted inputs, the e-paper driver, I²S, the 18 ms video queue and the 45 ms audio queue remained enabled. There is no unscripted live tail. The clock samples for the first six runs were 39,983–39,994 kHz.

**Use guarded for the best measured emulation timing.** The two runs reached 87.71–87.72% under 15 ms. The same 1,305 frames exceeded 15 ms in both runs. Keep span as an output comparison. Guarded incurred two additional audio block drops per run and issued fewer panel calls. All options remain experimental.

## Hardware results

One run contains 10,831 guest slices grouped into 10,784 frames. The strict under-15 count includes all frames. Ordinary counts exclude the 11 multi-slice transitions. Adjacent pairs overlap and include transitions. A guest deadline is usually 16.74 ms. The time available depends on the actual guest cycles. The last two columns concern playback and can disagree with the emulation work measurements.

| Build in test order | Mean ms | p99 ms | Under 15 ms | Missed guest deadline | Ordinary >20 ms | Pairs >20 ms | Late slices | Dropped audio blocks |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [Idle](../benchmarks/floor/arch-control.trace) | 10.470 | 22.323 | 9,338 | 934 | 236 | 47 | 283 | 21 |
| [Commands](../benchmarks/floor/arch-commands.trace) | 10.414 | 36.309 | 9,448 | 855 | 287 | 132 | 497 | 155 |
| [Span](../benchmarks/floor/arch-span.trace) | 10.427 | 22.297 | 9,350 | 915 | 228 | 47 | 280 | 21 |
| [Native paths](../benchmarks/floor/arch-paths.trace) | 11.571 | 24.208 | 8,127 | 2,171 | 1,062 | 545 | 1,077 | 32 |
| [All A](../benchmarks/floor/arch-combined-a.trace) | 11.538 | 36.374 | 8,250 | 2,084 | 978 | 494 | 1,181 | 166 |
| [All B](../benchmarks/floor/arch-combined-b.trace) | 11.538 | 36.358 | 8,245 | 2,090 | 980 | 487 | 1,172 | 166 |

### What changed

* **Span** advances a proven fixed-point interrupt handler and the following HALT up to the earliest possible next HBlank in one device call. It retains the exact PPU path, including stalls. Other interrupt sources, active peripherals, budget boundaries and unrecognized handlers keep the ordered fallback. Opening frames 353–412 averaged 15.324 ms versus 16.540 ms. The compiled simulator counted 24,372 device calls versus 32,111 on those slices. The lab count remained 257,357. The small whole-route timing difference alone is weak evidence.
* **Commands** lets the existing graphics worker consume timestamped APU register writes and fetch eligible 16–47 pixel fragments from frozen video memory. The CPU joins at reads, power and divider changes, queue limits and slice boundaries. The 48-slot queue processed 81,407 writes. In lab frames 6,827–10,784 mean work fell from 12.109 to 11.681 ms and frames over 20 ms from 116 to 100. However replay rows 2 and 30 accounted for all 119 additional frames over 35 ms. Commands and short fetches changed together.
* **Native paths** considers the entire profiled graph and permits straight and branching Xtensa regions without requiring a back edge. Hot entries and all exits must already be scalar dispatch boundaries. Profiling selects candidates, never operands or assumed memory values. This added 42 regions covering 457 sites to the existing 46 regions. It retains ordinary compiled Rust and interpreter fallbacks. It does not translate every instruction to handwritten assembly. In the lab, core 0 memory samples rose from 0.95 to 1.85 per sampled slice and instruction-bus accesses rose from 135,397 to 156,955. Instruction cache misses barely changed there (1,671 to 1,675). More native code hurt this workload.
* The first five application sizes in bytes were 2,327,104, 2,327,792, 2,327,200, 2,341,216 and 2,342,096. The combined run reused the same binary.

### Dual-core sampling

The 424 chosen slices include all 60 opening slices and 275 lab slices. The table shows the share of core 1 samples in the interrupt wait routine and average lab sample counts on core 0. Sampling is roughly once a millisecond. These percentages are regional estimates and include contention with other tasks. Work spent busy-waiting can still look active.

| Build | Opening wait | Lab wait | CPU and memory | PPU | Audio |
|---|---:|---:|---:|---:|---:|
| Idle | 47.6% | 36.2% | 5.71 | 2.50 | 1.60 |
| Commands | 41.5% | 29.7% | 5.70 | 2.51 | 1.16 |
| Span | 46.5% | 36.2% | 5.73 | 2.52 | 1.56 |
| Native paths | 48.1% | 34.7% | 7.15 | 2.51 | 1.61 |
| All A | 43.4% | 31.0% | 7.20 | 2.44 | 1.15 |
| All B | 43.8% | 31.5% | 7.18 | 2.50 | 1.19 |

## Follow-up on the board

The guarded variant combines span and commands while leaving NR32 wave-volume writes on the CPU. This lets repeated values take the original fast path without first waiting for ownership of the APU. The register-only variant also enables 34 additional native paths covering 356 sites, excluding new regions that require memory guards. Its regression means the extra memory guards alone cannot explain the slowdown.

| Build in test order | Mean ms | p99 ms | Under 15 ms | Missed guest deadline | Ordinary >20 ms | Pairs >20 ms | Late slices | Dropped audio blocks |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [Span repeat](../benchmarks/floor/arch-span-repeat.trace) | 10.423 | 22.351 | 9,351 | 915 | 231 | 47 | 269 | 21 |
| [Guarded A](../benchmarks/floor/arch-guarded-a.trace) | 10.199 | 21.983 | 9,459 | 839 | 215 | 45 | 230 | 23 |
| [Register paths](../benchmarks/floor/arch-registers.trace) | 11.342 | 23.938 | 8,245 | 2,086 | 915 | 404 | 916 | 34 |
| [Guarded B](../benchmarks/floor/arch-guarded-b.trace) | 10.199 | 21.981 | 9,460 | 848 | 213 | 44 | 232 | 23 |

Guarded queued 33,772 writes. Frames over 35 ms returned from 130 to 11 including transitions. The worst ordinary frame still cost 40.60 ms. In the lab, both guarded runs exceeded 15 ms on 658 frames. Core 1 interrupt wait was 29.1–30.3% in the lab and 41.6–42.1% in the opening. Lab core 0 audio samples fell to 1.15–1.20 per probe. CPU and memory still accounted for 5.70–5.75 and PPU for 2.52–2.59. The next experiment should separate native entry, early return and fallback costs. Increasing worker utilization alone gave misleading results in the first comparison.

The guarded application used 2,327,936 bytes and the register version used 2,338,944. The panel driver recorded 2,329 and 2,334 calls versus 2,408 for the span repeat. All ten runs matched all 51 checkpoints. Each of the two sessions started with two matching full reads and chip verification and ended with full 8 MiB verification and a return to the original Games menu.

## Accuracy and reproduction

The host checks compare full pixels, dirty masks, PCM blocks and audio tails on Yellow and both Red routes against the earlier runtime. They exercise the runtime with a host interpreter. The separate Xtensa simulator comparison exercises the generated code and checks each of 51 replay checkpoints against the reference. Hardware comparisons require matching slice boundaries, state and image signatures, sample counts, interpreter and HALT totals. The trace and dual-core sample CRCs are checked separately. Matching signatures cannot exclude shared emulator bugs or prove all-game accuracy. Output drops are audible risks even with identical generated PCM. Panel calls do not measure optical refresh.

Use the toolchains in [PLAYOUT.md](PLAYOUT.md), full training route from [YELLOW.md](YELLOW.md), private IRQ crate and host environment from [PIPELINE.md](PIPELINE.md), and rows and sample indices from [FLOOR.md](FLOOR.md). The runs reused the same trained CPU window and WRAM profile. For a fresh training run use a new private directory outside the repository for TRAIN. Use a separate OUT for builds. Run from rust with ROM pointing to a local cartridge.

```bash
set -euo pipefail
umask 077
unset WHOLE_NATIVE REGISTER_PATHS WRAM_PROFILE LOCAL_LEVEL EVENT_SPAN AV_COMMANDS
export FUNCTION_MODE=resident OUTLINE_RESIDENT=jump WRAM_FUSION=1 WRAM_LIMIT=40
nu scripts/train-resident.nu "$ROM" --auto compiler/tests/data/yellow-jp-v10.inc "$TRAIN"
export WRAM_PROFILE="$TRAIN/counts/sites.txt"
WHOLE_NATIVE=1 nu scripts/functions.nu "$ROM" "$TRAIN/all" "$OUT/native"
REGISTER_PATHS=1 nu scripts/functions.nu "$ROM" "$TRAIN/all" "$OUT/registers"
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
build_variant() {
    cargo run --locked --manifest-path ../Cargo.toml -- pipeline-build \
      "$ROM" "$1" "$OUT/rows" "$OUT/slices" "$OUT/$2" "$3"
}
build_variant "$TRAIN/game" control idle
build_variant "$TRAIN/game" commands commands
build_variant "$TRAIN/game" span span
build_variant "$OUT/native" paths idle
build_variant "$OUT/native" all combined
build_variant "$TRAIN/game" local guarded
build_variant "$OUT/registers" registers-local guarded
```

When reproducing with an existing private runtime, use the original trained game directory in place of TRAIN/game. For the two new compiler variants copy only src/guest/cartridge.rs and xtensa/cart_funcs_native.S from each new output into separate copies of that same trained game before calling build_variant. Retraining with a different runtime may change the profile and code layout.

For the host and compiled checks in PIPELINE.md use IDLE_IRQ=1 throughout. Set AV_COMMANDS=1 for commands, combined and guarded. Set EVENT_SPAN=1 for span, combined and guarded. Set LOCAL_LEVEL=1 only for guarded. Use scripts/tick-profile.nu on the corresponding build's game directory with the same runtime flags. The [control](../benchmarks/floor/arch-4.csv), [commands](../benchmarks/floor/arch-5.csv), [span](../benchmarks/floor/arch-6.csv), [native](../benchmarks/floor/arch-7.csv) and [combined](../benchmarks/floor/arch-8.csv) call histograms come from simulation. Only hardware captures supply performance results.

```bash
RUSTFLAGS='--cfg idle_irq --cfg stream_clock --cfg line_events --cfg latched_stat --cfg fused_lines --cfg event_span' cargo test --locked --offline --lib
RUSTFLAGS='--cfg av_commands' cargo test --locked --offline --test stream
cargo test --locked --offline --manifest-path compiler/Cargo.toml --features register-paths
nu scripts/check-stat-stream.nu
cd ..
dir=benchmarks/floor
cargo run --locked -- retest "$dir"/arch-{control,commands,span,paths,combined-a,combined-b}.trace
cargo run --locked -- retest "$dir"/arch-{span-repeat,guarded-a,registers,guarded-b}.trace
cargo run --locked -- dual-samples "$dir/idle-a.trace" "$dir/arch-span.trace" "$OUT/span/board.nm" "$OUT/symbols.csv"
```

The original idle, commands and broad native-only measurements used an older inlined idle loop. Current pipeline builds for those three controls differ in binary layout. Span, combined, guarded and register-path firmware reproduced byte for byte with the frozen training inputs. Use the exact symbol table for each capture. Small link layout changes can invalidate symbol attribution. Keep ROMs, generated code, symbols, firmware, backups and raw serial output private. The build commands never flash a device.
