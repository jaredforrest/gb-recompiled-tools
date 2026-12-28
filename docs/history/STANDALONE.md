# Profile-guided standalone Rust compiler

See [XTENSA.md](XTENSA.md) for the current compiler and measurements. The numbers below describe the earlier release before native generation was enabled by default.

This path generates the cartridge crate from a local DMG ROM and optional replay counts. It needs no previous bank code, C++ recompiler, C2Rust tool, hand-selected function addresses, or external assembly. The runtime retains translated Rust. ESP-IDF, board integration and original InkBoy drivers still require the private hardware seed and toolchain described in README.md. The compiled program must run with the exact ROM it was generated from.

## Reproduce

Use Linux, Bash, host Rust 1.98.1, and the absolute paths defined in README.md. For the main replay use the InkBoy pixel kit with host/keys.inc SHA-256 `93a2a1ed6ebf15d3afe85f84038689ab903874743884abf692b1f8e6d1b224c9`. The host compiler and profiling step can run without ESP-IDF. Set ROM to a local file. The board and simulator stages use the matching seed ROM. Keep the generated crates private because their instructions and constants derive from the cartridge.

```bash
set -eu
umask 077
mkdir -p private
ROM="$BASE/main/input.gb"
unset HYBRID CARTRIDGE REPLAY_ROWS
cargo test --manifest-path compiler/Cargo.toml --locked --offline
cargo test --release --locked --offline
rustc --edition 2021 -O scripts/check.rs -o private/check
bash scripts/profile "$ROM" "$KIT/host/keys.inc" private/counts
bash scripts/direct "$ROM" private/standalone --profile private/counts 16000
export PATH="$ESP_RUST/bin:$PATH" RUSTC="$ESP_RUST/bin/rustc"
export CARTRIDGE="$PWD/private/standalone" KIT QEMU
bash scripts/xtensa "$CARTRIDGE"
bash scripts/prepare "$BASE" private/standalone-board
(cd private/standalone-board && bash ../../scripts/build)
bash scripts/audit private/standalone-board/dual
bash scripts/run "$BASE" private/standalone-sim
python "$KIT/verify.py" private/standalone-sim/run.log
REPLAY_ROWS="$PWD/compiler/tests/data/alternate.inc" bash scripts/run "$BASE" private/alternate-sim
```

Use fresh directories on every run. Replay rows are trusted C initializer data containing decimal slice count, key mask and period. The host profiler records physical bank and PC at interpreter fetch. Frequency ties sort by bank then PC. The wrapper rejects a different ROM digest. Change the input script to exercise other paths or vary the site limit against the flash budget. A different script changes coverage. The optional roots-only path in README.md remains available without a profile.

The private bundle includes compact traces. To rerun the comparisons from the source directory use the following commands. For an independent optimized reference, prepare the compatibility library using the earlier migration source, then run the same scripts/run with CARTRIDGE pointing to that library. Use the same replay rows for each pair.

```bash
private/check measurements/optimized-repro.trace private/standalone-sim/run.log
private/check measurements/optimized-alt.trace private/alternate-sim/run.log
```

Each comparison exits 1 if any work metric increases. Exit 2 indicates missing or mismatched data. The main verifier separately enforces all 26,426 slices and 99 checkpoints. The alternate script has its own 18 checkpoints. Neither command flashes anything. The installed layout lacks the required gbrom partition. Keep the original firmware intact.

## What the compiler optimizes

- Select hot addresses and decode the actual bytes. Group entries into 512-byte pages and chain direct branches. Three nested calls bound the live page stack to four frames. A remap or unexpected return returns control to dispatch.
- Combine register operations, HRAM, guarded WRAM and stack accesses only within the runtime event budget. The scalar path preserves individual timed operations on a guard failure. Mapper writes in fixed ROM use the active MBC3 mapping.
- Match loop bodies, operands, branch targets and polarity for copies, polls, empty records and row transfers. A repeated-state check still compares registers, HRAM and all 8 KiB of WRAM. Its snapshot is word aligned. Frequency counts never supply emulated values.
- Preserve fallback for uncompiled sites. The fast runtime owner currently requires the inherited 1 MiB DMG MBC3 type 0x13 setup. The backend is generic over instruction patterns within that configuration. This is not a speed guarantee for other mappers.

The training run recorded 20,354 distinct ROM sites. The selected 16,000 sites generated 178 page functions. A separate host diagnostic counted 32,754 interpreter ROM fetches on that route. Instruction batching changes the number of fetches, so this does not establish a fallback cycle percentage. A 19,300-site experiment increased work. The synthetic tests exercise all lowerings against the real runtime types, exact-window fallback, stack writes, branches, bank changes and rejected loop variants.

## Measurements


**The strict parity gate fails on both routes.** All 99 main and 18 alternate checkpoint records match, including slice positions, guest cycles, sample counts, PC and state and mono audio digests. The state digest samples CPU, RAM, VRAM and framebuffer data. The alternate sequence was held out of the profile and uses the same cartridge. This checks the two routes only. It cannot establish equality at every instruction, hardware accuracy or performance across the whole game.

| Script and build | Slices | Total ticks | p99 | Peak |
|---|---:|---:|---:|---:|
| Main optimized Rust compatibility | 26,426 | 1,207,416,934 | 168,863 | 242,037 |
| Main standalone | 26,426 | 1,278,152,374 | 173,478 | 256,505 |
| Main change | | +5.858% | +2.733% | +5.978% |
| Alternate optimized Rust compatibility | 5,649 | 227,511,816 | 212,341 | 322,621 |
| Alternate standalone | 5,649 | 248,093,457 | 223,707 | 310,987 |
| Alternate change | | +9.046% | +5.353% | −3.606% |

For both sides of each pair the simulator uses the same harness, ESP-IDF reproducible build option, 40 MHz configuration and QEMU icount shift of 2. The comparison uses the frozen optimized library, including the old bank code. Neither its library nor its inputs are required to generate standalone Rust. The largest additional cost on the main route occurs at checkpoint 28, with 7,755,482 extra ticks over slices 5,658–7,157. The bundle includes per-checkpoint differences in measurements/standalone.csv.

**Why the earlier numbers differ.** Against the archived C trace the new main run uses 6.27% less total work. Against the archived Rust compatibility trace it uses 5.38% more. Two timestamped builds of the same standalone archive produced peaks of 252,582 and 307,974. Even metadata differences can affect simulated timing. The timestamped traces are included for transparency. Use the matched reproducible pair above for the decision. Do not select a run for its peak.

The profiler produced identical site counts twice. Regenerating from scratch produced the same Xtensa archive SHA-256 `9e5f7cb51da8f95d955d19d09db1398f0725b3b8836f6117c96b20834bea51d6`. Rebuilding the simulator twice with CONFIG_APP_REPRODUCIBLE_BUILD=y produced identical images and byte-identical full replay logs locally. Exact hashes can depend on the seed, toolchains and build environment.

**InkBoy hardware status.** The dual-core application is 2,632,192 bytes with 513,536 bytes free in the 3 MiB slot. The separate flash-mapped ROM is outside that size. The app and bootloader defaults pass the 40 MHz audit with dynamic frequency scaling, Wi-Fi and Bluetooth off. The real board build retains InkBoy display, controls and audio. No flash or physical timing test was performed. The simulator runs one core with internal RAM and checksum output. Its ticks measure simulated work per scheduler slice. They cannot establish real frame deadlines, PSRAM contention, live input latency, audio continuity, panel cadence or energy use.
