# GB Recompiled tools

Whole-cartridge analysis, bounded branch coverage expansion and host differential tests for [GB Recompiled](https://github.com/arcanite24/gb-recompiled). The scanner uses the upstream C++20 decoder and analyzer. The test runner links generated C with the C11 runtime. It needs no SDL, board, game files or network access after checkout for the synthetic tests.

## Build and test

Use Linux with Git, CMake 3.20+, Ninja, GNU patch, Python 3.9+, GCC and G++ with C++20 support. From this repository run

```sh
git clone https://github.com/arcanite24/gb-recompiled.git ../gb-recompiled
git -C ../gb-recompiled checkout 9150f87d82fa98abcb6ea22329170463f9702eb8
cmake -S . -B build -G Ninja -DGB_SOURCE="$(cd ../gb-recompiled && pwd)" -DCMAKE_BUILD_TYPE=Release
cmake --build build
ctest --test-dir build -V
```

CMake applies filter.patch to a build-directory copy of the pinned analyzer for gbselect. The source checkout stays untouched. gbscan links the original analyzer.

The test synthesizes a four-bank cartridge, checks exact selections at three budgets, rejects a truncated trace and checks exclusion of overlapping operands, HALT, indirect control, a nonterminal store, long paths and window crossings. It then compiles real output and runs 1,024 seeded trials per selected arm, plus trials starting at the conditional branches. A generated step that falls back to interpretation fails the test.

## Scan any supported local cartridge

```sh
build/gbscan /path/to/cart.gb report
```

Choose a fresh directory. banks.csv gives physical bank counts for two passes. The entry-driven pass uses upstream control-flow analysis with aggressive scanning and all-bank seeding disabled. The broad pass enables both. Built-in title annotations are off in the scanner. sites.csv lists broad candidates with decimal addresses, decoder timing metadata and control or memory classes. diagnostics.csv records upstream analysis issues. candidates.map is a byte mask. Both passes can decode data or miss executable code. Counts are estimates of possible instruction starts, never proof of reachability or runtime speed.

## Expand a local execution trace

```sh
build/gbscan /path/to/cart.gb expanded /path/to/trace.map 64
S3_PC_MAP="$PWD/expanded/pcs" build/gbselect --reachable-only --use-trace expanded/entries.txt --limit 0 /path/to/cart.gb -o generated
```

The optional input map comes from your own instrumentation. Allocate one zero byte per ROM byte. Before each executed ROM opcode, mark its physical offset with 1 or 3 for a dispatch entry. Preserve entry bits across visits. Use the resolved bank times 16384 plus the low 14 PC bits. Exclude RAM execution and operand bytes. Use the same cartridge revision for all steps. The scanner validates length and values only. This format assumes bank zero in the lower window and nonzero banks in the upper window. Remapped lower windows and aliases need extra mapping information.

For each observed conditional JR or JP with one observed successor, follow the other path for up to eight instructions. Require a rejoin at an observed opcode in the same window, reject occupied bytes, stop at control transfers and interrupt-mode changes, and allow stores only as the final instruction. A rejoin describes static layout. A store can still change the active bank. The normal runtime remains responsible for mapper behavior and all hardware timing.

arms.csv records candidates and selections. Shorter paths win first, then physical order. The budget caps added instruction starts. Measure linked bytes separately. pcs preserves the original trace, and entries.txt contains decimal bank and hexadecimal PC pairs. gbselect uses this map to constrain exploration. Missing code still needs the interpreter.

## Check selected paths without playing through them

```sh
python3 test.py "$PWD/build/gbscan" "$PWD/build/gbselect" cc /path/to/cart.gb /path/to/trace.map 64
```

Use a budget that selects at least one path. This command regenerates in a temporary directory. It enters each selected arm directly with randomized registers, HL in WRAM, interrupts disabled and continuous device clocks. It checks step cycles, CPU registers and flags, bank, divider, I/O, DMG WRAM and VRAM, PPU and synchronized APU state. The harness uses an 8-bit bank setup and targets ordinary DMG mappings. Unsupported configurations, uncompiled entries and state mismatches should be investigated individually.

The two engines share the device runtime. A match cannot rule out shared device bugs, invalid mapper assumptions or errors specific to multi-instruction scheduling. Keep independent replay comparisons, hardware test cartridges and on-device benchmarks. Reserve unseen input routes for evaluation. Track slow windows alongside averages.

## Local data

Only the listed source files are allowed by .gitignore. Keep cartridges, captures, reports, generated C and firmware local. Generated artifacts may embed the entire input. The MIT license includes the upstream attribution for the analyzer patch.
