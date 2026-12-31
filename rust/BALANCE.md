# CPU continuations and dual-core scheduling on InkBoy

This comparison uses the [guarded runtime](ARCHITECTURE.md) and the same locally trained Japanese Yellow v1.0 cartridge. All runs use DMG mode, both ESP32-S3 cores at 40 MHz, scripted inputs, I²S and the InkBoy panel pipeline. The benchmark covers 51 input rows, 10,831 slices and 10,784 guest frames. It has no interactive tail. There are 424 dual-core probes, including 60 opening and 275 lab slices.

## Hardware results

**Worker alone led on the strict target at 87.88%.** The fresh control reached 87.76%. The 13-frame gain came with one extra adjacent pair above 20 ms. Only the combined image was repeated in this session. Keep these options experimental given the small margins, run-to-run variation and the loss of panel calls on the combined build.

| Build | Mean ms | p99 ms | Under 15 ms | Prior misses now under 15 ms | Ordinary >20 ms | Pairs >20 ms | Late slices | Dropped blocks |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [control](../benchmarks/floor/balance-control.trace) | 10.198 | 21.877 | 9,464 | 13 | 212 | 44 | 233 | 23 |
| [native](../benchmarks/floor/balance-native.trace) | 10.193 | 22.094 | 9,463 | 12 | 211 | 44 | 228 | 23 |
| [worker](../benchmarks/floor/balance-worker.trace) | 10.159 | 21.971 | 9,477 | 30 | 205 | 45 | 227 | 22 |
| [deadline](../benchmarks/floor/balance-deadline.trace) | 10.163 | 21.831 | 9,468 | 36 | 208 | 46 | 227 | 23 |
| [all-a](../benchmarks/floor/balance-all-a.trace) | 10.176 | 21.635 | 9,453 | 34 | 209 | 48 | 230 | 23 |
| [all-b](../benchmarks/floor/balance-all-b.trace) | 10.176 | 21.840 | 9,460 | 40 | 208 | 48 | 232 | 23 |

The worker missed 813 guest deadlines versus 834 for control and issued the same 2,330 panel calls. Combined issued 2,319 and 2,315. The worst ordinary frame was 40.676 ms for worker and 40.614 ms for control. All six recordings had three ordinary frames above 35 ms. Software panel calls cannot establish optical response.

On the 1,305 historical misses the fresh control averaged 18.415 ms, worker 18.337 ms and both combined runs 18.352 ms. Outside that set, the control missed the strict target on 28 frames, worker on 32 and combined on 60 and 59. Across the historical pair and all six new runs, 1,212 frames consistently exceeded 15 ms. That set is worth profiling across bank switches and device synchronization points. The additional native coverage made little difference to those costs overall.

### Where the second core spent time

| Build | Remote jobs | Core 1 opening wait | Core 1 lab wait | Lab mean ms | CPU wait on slow probes µs | Graphics worker time on slow probes µs |
|---|---:|---:|---:|---:|---:|---:|
| Control | 165,856 | 42.0% | 28.7% | 11.677 | 111 | 1,268 |
| Native | 165,848 | 41.0% | 29.6% | 11.670 | 114 | 1,276 |
| Worker | 165,936 | 42.0% | 30.8% | 11.639 | 129 | 1,338 |
| Deadline | 173,124 | 38.4% | 28.8% | 11.630 | 177 | 1,671 |
| All A | 172,888 | 39.2% | 28.7% | 11.646 | 190 | 1,640 |
| All B | 172,880 | 38.4% | 29.4% | 11.648 | 211 | 1,729 |

Wait percentages count samples in the interrupt wait routine, so spinning and unrelated tasks can appear busy. Opening means slices 364–423. Lab timing uses frames 6,827–10,784, with 275 sampled lab slices. The last two columns average 54 probed slices within the historical misses. Worker time includes any interleaved audio in the graphics consumer. Publishing earlier reduced leftover drawing on the CPU from 81 µs to 32–35 µs in the combined runs, but increased CPU waits by 79–99 µs. Reducing the work before a dependency and measuring both cores at the join is a better next test than increasing handoffs further.

### Validation

All five applications rebuilt byte for byte with the frozen training inputs. Sizes for control, native, worker, deadline and all were 2,327,936, 2,329,520, 2,328,816, 2,328,752 and 2,331,216 bytes. The bootloader and application configurations passed the 40 MHz checks with radios off. Measured clock samples ranged from 39,979 to 39,993 kHz.

All six hardware runs matched the same guest slice boundaries and 51 checkpoints each, including state and image signatures, sample totals, interpreter counts and HALT cycles. Trace and dual-core CRCs passed. Compiled Xtensa simulator runs also matched all 51 reference records. Host runtime comparisons passed on Yellow and both Red routes for pixels, dirty masks, PCM blocks and audio tails. The host renderer checks run with an interpreter. The native pass was exercised on Yellow by the simulator and hardware. These comparisons can miss shared emulator defects, and identical generated samples can still be dropped during playback.

## Experiments

* **Native** keeps the guest register file in Xtensa registers through supported loop exits. The compiler discovers a wider control-flow graph for each existing region. New side exits need a known scalar entry in the same physical bank. Every block retains the event budget and memory guards. The unchanged generated Rust dispatches into 46 native regions, of which 12 grew by a total of 64 instruction sites. This is bounded persistence. Unsupported instructions and synchronization still return to the runtime.
* **Worker** snapshots prior sprite positions before replacing the saved line key. The pixel worker computes the union of the previous and current sprite footprints. It also fetches and decodes just the tiles touched by a short background span from the frozen VRAM mirror. The CPU retains the PPU mode clock, sprite stalls, interrupt order and window decisions.
* **Deadline** compares elapsed processor cycles to scanline progress once per four queued jobs. At 40 MHz the 15 ms budget is 600,000 cycles. It budgets 3,750 cycles per visible line and 60,000 for the tail. It publishes every four jobs when behind or on lines 136–143, otherwise every 16. The guarded control uses eight. The worker checks for pending audio before each batch. Counters measure publications, which can coalesce into one worker wake. The policy changes only host scheduling. The host replay alternates both scheduling cases deterministically.
* **All** combines the native output and both runtime switches. No path uses a cartridge address, replay identity or slow-frame list to select the optimization.

## Reproduction

Use the environment and private training directories in [ARCHITECTURE.md](ARCHITECTURE.md). Train with the full route. Use the shorter rows and probe indices in [FLOOR.md](FLOOR.md) only for the benchmark. Keep all ROMs, generated sources, profiles, symbol maps, raw logs and backups outside the repository. From the rust directory run the following in Bash with Nushell installed.

```bash
set -euo pipefail
umask 077
unset PERSIST_NATIVE WHOLE_NATIVE REGISTER_PATHS WORKER_CLIP DEADLINE_JOBS
export FUNCTION_MODE=resident OUTLINE_RESIDENT=jump WRAM_FUSION=1 WRAM_LIMIT=40
export WRAM_PROFILE="$TRAIN/counts/sites.txt"
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
PERSIST_NATIVE=1 nu scripts/functions.nu "$ROM" "$TRAIN/all" "$OUT/extended"
cmp "$TRAIN/game/src/guest/cartridge.rs" "$OUT/extended/src/guest/cartridge.rs"
cp -r "$TRAIN/game" "$OUT/linked"
cp "$OUT/extended/xtensa/cart_funcs_native.S" "$OUT/linked/xtensa/"
build_variant() {
    cargo run --offline --locked --manifest-path ../Cargo.toml -- pipeline-build \
      "$ROM" "$1" "$OUT/rows" "$OUT/slices" "$OUT/$2" "$3"
}
build_variant "$TRAIN/game" control guarded
build_variant "$OUT/linked" native guarded
build_variant "$TRAIN/game" worker worker-clip
build_variant "$TRAIN/game" deadline deadline
build_variant "$OUT/linked" all balanced
cargo test --offline --locked --manifest-path compiler/Cargo.toml --features persistent-native
nu scripts/check-stat-stream.nu
```

For the host and simulator checks, enable the guarded settings in ARCHITECTURE.md. Set WORKER_CLIP=1 for worker and all, DEADLINE_JOBS=1 for deadline and all. Use nu scripts/check-raster-route.nu for the host route check, then nu scripts/tick-profile.nu for each compiled game. Require the 51 simulator checkpoint records and COMPLETE before testing hardware. Follow the backup and restore procedure in [PLAYOUT.md](PLAYOUT.md) with explicit device authorization.

From the repository root, compare the recorded timings using the first two historical guarded runs to fix the set of 1,305 frames that exceeded 15 ms in both. The selection is independent of the new recordings. The other column counts frames at or above 15 ms outside that set. Adjacent pairs overlap and include transitions. Ordinary counts exclude 11 multi-slice frames.

```bash
dir=benchmarks/floor
cargo run --offline --locked -- retest --cohort 2 \
  "$dir"/arch-guarded-{a,b}.trace "$dir"/balance-{control,native,worker,deadline,all-a,all-b}.trace
```

Both fresh 8 MiB reads matched the prior original image and chip digest. Full flash verification passed after restoration and the original firmware returned to the Games menu.
