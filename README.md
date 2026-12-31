# GB Recompiled tools

See [the 40 MHz native and graphics worker comparisons](rust/BALANCE.md) for the latest Yellow profiling, accuracy tests and build instructions.

The [InkBoy Rust recompiler and runtime](rust/README.md) live in `rust/`. The [selective compilation experiment](rust/SELECTIVE.md) met the 15 ms deadline on 24,952 of 26,366 frames at 40 MHz. It remains opt-in. The [default build](rust/SYNC.md) met 24,911 deadlines. Run its build commands inside `rust/`. The [history and recovery guide](RUST_HISTORY.md) explains how to reproduce the comparison or recover any earlier experiment.

The [compiled CPU and work RAM experiment](rust/DENSE_CPU.md) remains opt-in. It reduced simulated work but missed 97 more deadlines on the InkBoy.

For recorded traces, run `cargo run --locked -- geometry benchmarks/geometry` at the repository root. The same binary provides `frames`, `deadlines`, `cache-windows` and `pc-samples`. Use `--help` on each command for its arguments. Historical experiment notes describe the tools in their original bundles.

See [the direct-jump and dual-core benchmarks](rust/DUAL.md) for the 40 MHz InkBoy measurements. The exact measured queue implementation is at commit `500b17d`. The refactored runtime on main carries the same changes in its split modules.

See [the parallel scanline comparison](rust/CLIPS.md) for dense graphics and short pixel runs.

See [the word-sized dispatch comparison](rust/WORD_DISPATCH.md) for the latest compiled CPU measurements.

[Build the timestamped 40 MHz InkBoy playback experiment](rust/PLAYOUT.md) for on-device scheduling tests.

[Replay hardware captures in the offline scheduling simulator](SCHEDULE.md) to compare latency, display cadence and audio buffering.

For slow frames and consecutive overruns, see [the smoothness comparison](SMOOTHNESS.md).
See also [the Oak’s lab scroll and scheduling benchmark](rust/SCROLL.md).

## Rust host tools

Use current stable Rust and Cargo on Linux. From this checkout run

```sh
cargo build --locked
cargo test --locked
cargo test --locked --manifest-path rust/compiler/Cargo.toml --all-features
cargo test --locked --manifest-path rust/Cargo.toml --release
```

Cargo builds `gbscan`, `gbselect` and `gbtools` together. Once the locked crates are cached these commands also work with `--offline`. The host workflow needs no external recompiler checkout, C++ compiler, generated C, bindgen or device. The optional CMake wrapper runs Cargo and copies all three tools to the build directory. Use a fresh build directory when migrating.

The analyzer is a Rust port of [GB Recompiled at 9150f87](https://github.com/arcanite24/gb-recompiled/tree/9150f87d82fa98abcb6ea22329170463f9702eb8). Its ordered reports, bank mapping, inferred targets and diagnostics are tested against the original. The Rust compiler and guest runtime are in `rust/`.

## Generate a Rust cartridge

```sh
target/debug/gbtools fixture input
target/debug/gbscan input/cart.gb report
target/debug/gbscan input/cart.gb expanded input/trace.map 100
S3_PC_MAP="$PWD/expanded/pcs" target/debug/gbselect --reachable-only \
    --use-trace expanded/entries.txt --limit 0 input/cart.gb -o generated
cargo build --locked --offline --manifest-path generated/Cargo.toml
```

Use fresh output directories. `gbselect` generates a standalone Rust library crate with the guest runtime, compiled cartridge code, license and a ROM digest. Keep the original ROM for execution. The host must provide the exact immutable ROM buffer for its full lifetime. Call `cart_matches(data, size)` before assigning the ROM pointer. If you move the generator away from this checkout, pass `--runtime-dir /path/to/rust`.

Without a map, `gbselect` uses the same broad discovery as `gbscan`. Use `--reachable-only` for entry-driven discovery. Extra trace roots extend this set. With a map only marked physical starts are eligible. A positive `--limit` caps the selection in bank and address order. Zero removes the cap. Uncompiled sites, exceptional fetches and unsupported instructions use the Rust interpreter. The generator targets DMG cartridges and rejects color-only ROMs. It does not implement the full upstream CLI or its C output format.

## Regression checks

```sh
target/debug/gbtools differential
target/debug/gbtools differential /path/to/cart.gb /path/to/trace.map 64
```

The first command generates a four-bank fixture and tests trace rejection, budgets of 0, 3 and 100, all 84 selected sites, fallback, ROM identity and guarded instruction chains. The second uses local input. Choose a budget that selects at least one arm. Both compare emitted execution with the Rust interpreter for 1,024 seeded trials per arm, starting both at the arm and at its conditional branch. The tests compare timing, registers, flags, bank, divider, memory, PPU and synchronized APU state.

`cargo test --test reference` also checks five untraced reports against the original scanner and 40,931 CPU snapshots against the original and fused cartridges. The baseline was recorded with [the previous host tools](https://github.com/jaredforrest/gb-recompiled-tools/tree/b860ff13d37158d8b512225cdc9e0efd83fe3689). These synthetic comparisons cannot detect every shared runtime bug or establish physical device timing.

## Scan any supported local cartridge

```sh
target/debug/gbscan /path/to/cart.gb report
```

Choose a fresh directory. banks.csv gives physical bank counts for two passes. The entry-driven pass uses bank-aware control-flow analysis with aggressive scanning and all-bank seeding disabled. The broad pass enables both. Built-in title annotations are off in the scanner. sites.csv lists broad candidates with decimal addresses, decoder timing metadata and control or memory classes. diagnostics.csv records static analysis issues. candidates.map is a byte mask. Both passes can decode data or miss executable code. Counts are estimates of possible instruction starts, never proof of reachability or runtime speed.

## Expand a local execution trace

```sh
target/debug/gbscan /path/to/cart.gb expanded /path/to/trace.map 64
S3_PC_MAP="$PWD/expanded/pcs" target/debug/gbselect --reachable-only --use-trace expanded/entries.txt --limit 0 /path/to/cart.gb -o generated
```

The optional input map comes from your own instrumentation. Allocate one zero byte per ROM byte. Before each executed ROM opcode, mark its physical offset with 1 or 3 for a dispatch entry. Preserve entry bits across visits. Use the resolved bank times 16384 plus the low 14 PC bits. Exclude RAM execution and operand bytes. Use the same cartridge revision for all steps. The scanner validates length and values only. This format assumes bank zero in the lower window and nonzero banks in the upper window. Remapped lower windows and aliases need extra mapping information.

For each observed conditional JR or JP with one observed successor, follow the other path for up to eight instructions. Require a rejoin at an observed opcode in the same window, reject occupied bytes, stop at control transfers and interrupt-mode changes, and allow stores only as the final instruction. A rejoin describes static layout. A store can still change the active bank. The normal runtime remains responsible for mapper behavior and all hardware timing.

arms.csv records candidates and selections. Shorter paths win first, then physical order. The budget caps added instruction starts. Measure linked bytes separately. pcs preserves the original trace, and entries.txt contains decimal bank and hexadecimal PC pairs. gbselect uses this map to constrain exploration. Missing code still needs the interpreter.

## Local data and older output

Keep cartridges, captures, reports, generated crates and firmware local. Artifacts may embed game content. See [the MIT attribution](LICENSE). The retired C post-processors are available in [the historical revision](https://github.com/jaredforrest/gb-recompiled-tools/tree/0f2858b227d5ba4fe04f31b4c9e27b380d7109d6/LEGACY.md).
