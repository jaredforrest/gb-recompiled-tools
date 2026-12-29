# Exact mixed Rust build

This path preserves a trusted optimized Rust build while moving instruction emission into the generic Rust compiler. It depends on a private template. The [independent backend](FUNCTIONS.md) still has a performance gap. The project does not need the previous C++ generator, C2Rust or compiled objects after template export. ESP-IDF, the board drivers and a matching private simulator seed are still required.

## What is generated

The exporter takes the address map, matching local DMG ROM and previously optimized Rust crate. For each function it tries a whole-function translation first, including linear sequences, timed returns and the supported relocated DMA loop. In complex functions it removes only matching timed operations. Markers identify a function and instruction index, with continuation labels for conditional edges. Exact reconstruction is checked before saving. A mixed body retains its other operations, control flow, fusion and helper decisions. The private template includes the reference runtime, dispatch machinery, bank modules and Cargo manifests. It preserves the separate bank crate at optimization level 2 and the application's level 3 build without fat LTO.

The builder re-decodes removed instructions from the ROM using the address map, regenerates the Rust code and checks every reconstructed source and manifest against the recorded hashes. It then recovers native regions and regenerates the Xtensa assembly from the ROM. A hash mismatch is fatal. Only use trusted local inputs. The manifests detect changes and do not authenticate a supplied template.

On the tested cartridge, 40 whole functions were generated and 526 were mixed. The coverage report counted 15,504 emitted site records out of 19,962, including six relocated DMA sites. This is a count of matched operations, not independent coverage of the control-flow graph, bytes, or execution time. A mixed site can still have alternatives such as a separately retained fast path. Keep the template private alongside the matching cartridge.

## Reproduce

Use the pinned SDK, Rust toolchains and simulator setup in README.md and [FUNCTIONS.md](FUNCTIONS.md). Begin at the project root with host Rust. Set ROM to the local cartridge. If using the supplied private template, unpack its layout directory under private and skip the export. To create a new layout, set OLD to the matching optimized Rust crate and use a map directory made by scripts/function-map.

```bash
set -eu
umask 077
mkdir -p private
# One-time export only
bash scripts/parity export "$ROM" private/frequencies "$OLD" private/layout
```

Use a fresh output directory each time. These commands run a simulator and never flash the device.

```bash
set -eu
umask 077
unset NATIVE_TEST HYBRID REPLAY_ROWS
bash scripts/parity build "$ROM" private/layout private/exact
(
  export PATH="$ESP_RUST/bin:$PATH" RUSTC="$ESP_RUST/bin/rustc" KIT QEMU
  export CARTRIDGE="$PWD/private/exact"
  bash scripts/xtensa "$CARTRIDGE"
  bash scripts/prepare "$BASE" private/exact-board
  (cd private/exact-board && bash ../../scripts/build)
  bash scripts/audit private/exact-board/dual
  bash scripts/run "$BASE" private/exact-main
  REPLAY_ROWS="$PWD/compiler/tests/data/alternate.inc" bash scripts/run "$BASE" private/exact-alt
)
bash scripts/compare-builds "$REFERENCE_ELF" private/exact-board/dual/out/*.elf \
  measurements/optimized-repro.trace private/exact-main/run.log \
  measurements/optimized-alt.trace private/exact-alt/run.log private/exact-comparison
```

The last command requires the unstripped optimized reference ELF. The source archive includes the reference traces and fresh mixed.trace and mixed-alt.trace. Run the host component tests with `cargo test --locked --offline --manifest-path compiler/Cargo.toml`.

## Verified locally

Both bootloader and application configurations passed the dual-core 40 MHz audit. The 2,674,448-byte application binary matched the reference byte for byte. All 566 body symbols and nine native routines matched in size, address and bytes. The flash code, IRAM text and vectors matched in full. The static library SHA-256 was 3322bf754531d5c826db1a2f887bda8172675ddf96dcd963a7c00acff446d6df.

Both freshly built simulator images matched their prior control images. Both were replayed. As more sites were migrated, the reconstituted sources, assembly and static archive remained byte-identical to the replayed build. The final board application was rebuilt and compared again.

| Replay | Slices | Checkpoints | Total work | p99 | Maximum |
|---|---:|---:|---:|---:|---:|
| Main | 26,426 | 99 | 1,207,416,934 | 168,863 | 242,037 |
| Alternate | 5,649 | 18 | 227,511,816 | 212,341 | 322,621 |

All paired counters and recorded checkpoints matched. These are simulator units. Matching the reference preserves its performance and existing accuracy limitations. It cannot establish real-time frame delivery or perfect emulation on hardware.
