# Standalone function compiler

The function backend builds guest operations from a local DMG ROM. This prototype recovered the boundaries of 565 ROM functions plus one RAM routine from a previous build. It regenerates the code for those functions, including the nine native regions. The previous compiler's exact optimization decisions, Rust control flow, literal placement and linked instruction stream have **not** been reproduced.

## Inputs and scope

The one-time exporter reads the previous generated C text for symbol ownership, instruction labels, native region heads and exits. It also identifies the source offset of a unique supported DMA stub in the ROM. It does not compile C, import the existing Rust bodies or copy assembly. The independent compiler then takes three private inputs, the matching ROM, a frequency profile and the address map. Building the map from a ROM alone is still open. Without the map the existing scripts/direct route remains available.

The map is a UTF-8 file with hexadecimal addresses and one record per line. A different frontend can supply the same format.

* `fn 00:0100 0100 0103` assigns the listed instruction starts to the specified function. Use physical bank zero below 4000 and the selected bank at 4000 through 7fff. Each head must be included and no instruction start can belong to two functions.
* `native 02:4300 4320 4324` specifies a native entry and the addresses where discovery must stop. The ROM supplies opcodes and branch destinations.
* `dma ff90 12345` specifies the writable RAM destination and decimal ROM file offset. The supported pattern loads the DMA source page, writes the DMA register, delays and returns. The compiler validates the source and generated code verifies the live copy before using the timed runtime helper.

Use trusted maps paired with their cartridge. This code retains the existing DMG MBC3 optimization restrictions. Unsupported inputs go through runtime fallback or fail generation. All profile counts affect optimization only. The function backend uses a sparse lookup table, guarded timed operations, direct calls with one level of nesting, scalar entry points on cold paths, and fusion on hot paths. The unit of compilation is a function, with internal branches and side exits. A lookup inside a fused run can still fall back.

## Reproduce

Follow README.md for the pinned SDK, simulator and absolute environment variables. Start from the project root with the **host** Rust toolchain. These commands create new directories and do not write to an InkBoy.

```bash
set -eu
umask 077
unset CARTRIDGE HYBRID NATIVE_TEST REPLAY_ROWS
mkdir -p private
ROM="$BASE/main/input.gb"
cargo test --locked --offline --manifest-path compiler/Cargo.toml
cargo test --release --offline --locked
rustc --edition 2021 --test scripts/compare-functions.rs -o private/test-compare
private/test-compare
bash scripts/profile "$ROM" "$KIT/host/keys.inc" private/frequencies
bash scripts/function-map "$BASE" private/frequencies
bash scripts/functions "$ROM" private/frequencies private/functions
```

After export, only rom.sha256, sites.txt and functions.txt from private/frequencies are required for the last command. Keep the generated crate and maps private. The ESP-IDF board and simulator harnesses still use the earlier private SDK seed. Use a subshell to restore the host compiler after building.

```bash
(
  export PATH="$ESP_RUST/bin:$PATH" RUSTC="$ESP_RUST/bin/rustc" KIT QEMU
  export CARTRIDGE="$PWD/private/functions"
  bash scripts/xtensa "$CARTRIDGE"
  bash scripts/prepare "$BASE" private/fn-board
  (cd private/fn-board && bash ../../scripts/build)
  bash scripts/audit private/fn-board/dual
  bash scripts/native-check "$CARTRIDGE" "$BASE" private/fn-oracle
  bash scripts/run "$BASE" private/fn-main
  REPLAY_ROWS="$PWD/compiler/tests/data/alternate.inc" bash scripts/run "$BASE" private/fn-alt
)
```

Use a matching unstripped reference board ELF and its two baseline logs. Bundled optimized traces can replace the logs. Running this command on the standalone build is expected to return 1 while parity is outstanding.

```bash
bash scripts/compare-builds "$REFERENCE_ELF" private/fn-board/dual/out/*.elf \
  measurements/optimized-repro.trace private/fn-main/run.log \
  measurements/optimized-alt.trace private/fn-alt/run.log private/comparison
```

The comparator reads linked Xtensa ELF sections and symbols with the SDK's nm and objdump. It reports missing, extra, moved, changed and exact symbols, including the first differing byte and both sizes. The literal pool can live outside a function. The full executable-section comparison checks load addresses and those bytes too. Both replays must have matching checkpoints, identical per-slice counters and no metric regressions. A lower counter fails exact equality. A nonzero status indicates a difference or an error. Inspect all reports before interpreting it. These checks do not cover all game states, data sections or real hardware timing.

## Initial results

For the current implementation and comparison reports see [Instruction lowering and register allocation](LOWERING.md). The measurements below describe the previous function backend.

The address map yielded 565 ROM bodies, 19,956 decoded ROM sites and one guarded DMA routine. The selected policy produced 15,241 explicit match arms, plus single-return leaves. The other instruction starts can be internal to fused runs. All 566 body symbols are present in the ELF. The reference's 566 body symbol sizes sum to 1,779,794 bytes. The new total is 1,944,997 bytes. These sums count aliases separately. The standalone bodies differ in code generation and layout. None had an identical linked byte sequence. The nine native Xtensa routines match byte for byte at different addresses. The control build with existing bank sources matches all 575 symbols, all executable sections and all replay counters exactly.

The first unbounded inlining attempt exceeded the 3 MiB board slot by 211,376 bytes. Moving all timing helpers out of line fit but raised main work by 5.018%. Keeping separate scalar entries at every instruction with limited fusion raised it by 11.827%. The selected policy uses shared helpers for runs below 100 observed visits and inline guards and fusion on hotter paths. It retains guarded native code and branch exits. No clock or partition size changes were made.

| Measured work | Reference | Function backend | Change |
|---|---:|---:|---:|
| Main total | 1,207,416,934 | 1,236,157,791 | +2.380% |
| Main p99 | 168,863 | 149,547 | −11.439% |
| Main maximum | 242,037 | 254,122 | +4.993% |
| Alternate total | 227,511,816 | 238,733,843 | +4.933% |
| Alternate p99 | 212,341 | 222,419 | +4.746% |
| Alternate maximum | 322,621 | 307,253 | −4.763% |

All 99 main and 18 alternate state and audio checkpoints matched over 32,075 slices. The native-only interpreter test passed 2,304 cases, 1,828 of which executed instructions. The largest main deficit was 4,688,983 ticks at checkpoint 28. The largest alternate deficit was 2,704,131 ticks at checkpoint 13. Compared with the previous standalone page compiler, the main work gap narrowed from 2.649% and the alternate gap increased from 4.217%. This backend remains opt-in.

The dual-core app is 2,789,328 bytes with 356,400 bytes free. The separate ROM is flash mapped. The application and bootloader passed the 40 MHz configuration audit with dynamic scaling, Wi-Fi and Bluetooth disabled. No board was flashed. QEMU uses a single active core, internal RAM and checksum sinks with icount shift 2. Simulated work is not an on-device frame rate, and sampled state equality cannot prove accuracy across an entire game.

For the pinned build the standalone libinkboy.a SHA-256 was e5b780d4e150ef972738f0b7a840d190a7d4a178cb40ff00ec1508d4afc4c456. The private bundle includes functions.trace, functions-alt.trace and the corresponding interval CSVs. It excludes the function map, per-symbol reports, cartridge, generated source, firmware and SDK.
