# GB Recompiled tools

The [InkBoy Rust recompiler and runtime](rust/README.md) live in `rust/`. The [selective compilation experiment](rust/SELECTIVE.md) met the 15 ms deadline on 24,952 of 26,366 frames at 40 MHz. It remains opt-in. The [default build](rust/SYNC.md) met 24,911 deadlines. Run its build commands inside `rust/`. The [history and recovery guide](RUST_HISTORY.md) explains how to reproduce the comparison or recover any earlier experiment.

The [compiled CPU and work RAM experiment](rust/DENSE_CPU.md) remains opt-in. It reduced simulated work but missed 97 more deadlines on the InkBoy.

For recorded traces, run `cargo run --locked -- geometry benchmarks/geometry` at the repository root. The same binary provides `frames`, `deadlines`, `cache-windows` and `pc-samples`. Use `--help` on each command for its arguments. Historical experiment notes describe the tools in their original bundles.

## Host tools

Whole-cartridge analysis, bounded branch coverage expansion and host differential tests for [GB Recompiled](https://github.com/arcanite24/gb-recompiled). The Rust scanner handles trace validation, branch recovery, coverage budgets and reports. It reads ordered instruction and diagnostic records from the upstream C++20 analyzer through gbselect. The Rust differential harness links the upstream generated C and C11 runtime. It regenerates bindings for each build because the scheduler pass changes the context layout. It needs no SDL, board, game files or network access after checkout for the synthetic tests.

## Build and test

Use Linux with Git, CMake 3.20+, Ninja, GNU patch, current stable Rust and Cargo, bindgen-cli 0.72 with Clang and libclang, GCC and G++ with C++20 support. From this repository run

```sh
git clone https://github.com/arcanite24/gb-recompiled.git ../gb-recompiled
git -C ../gb-recompiled checkout 9150f87d82fa98abcb6ea22329170463f9702eb8
cmake -S . -B build -G Ninja -DGB_SOURCE="$(cd ../gb-recompiled && pwd)" -DCMAKE_BUILD_TYPE=Release
cmake --build build
ctest --test-dir build -V
```

CMake builds gbscan with Cargo and places it beside gbselect. Keep these binaries together. CMake applies two small patches to build-directory copies of the upstream sources. The source checkout stays untouched.

- `filter.patch` restricts code generation to an optional S3_PC_MAP.
- `analysis.patch` exposes the pinned analyzer’s instruction fields and diagnostics via `gbselect --analysis-records`. The Rust scanner clears S3_PC_MAP for both passes, checks the record stream and applies trace selection itself. The two passes read the same temporary snapshot as branch recovery. The snapshot is removed after analysis.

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
build/cargo/debug/gbtools differential "$PWD/build/gbscan" "$PWD/build/gbselect" cc /path/to/cart.gb /path/to/trace.map 64
```

Use a budget that selects at least one path. This command regenerates in a temporary directory. It enters each selected arm directly with randomized registers, HL in WRAM, interrupts disabled and continuous device clocks. It checks step cycles, CPU registers and flags, bank, divider, I/O, DMG WRAM and VRAM, PPU and synchronized APU state. The harness uses an 8-bit bank setup and targets ordinary DMG mappings. Unsupported configurations, uncompiled entries and state mismatches should be investigated individually.

The two engines share the device runtime. A match cannot rule out shared device bugs, invalid mapper assumptions or errors specific to multi-instruction scheduling. Keep independent replay comparisons, hardware test cartridges and on-device benchmarks. Reserve unseen input routes for evaluation. Track slow windows alongside averages.

## Local data

Only the listed source files are allowed by .gitignore. Keep cartridges, captures, reports, generated C and firmware local. Generated artifacts may embed the entire input. The MIT license includes the upstream attribution for the analyzer patch.

## Fuse generated instructions

`gbtools fuse` is an optional build-time pass for a **little-endian DMG runtime with a verified event window**. It recognizes the generated C format at the pinned revision. It has no cartridge addresses, symbols or object code. It leaves the original code and interior dispatch labels intact. Use two fresh copies of the same generated cart project.

~~~sh
build/cargo/debug/gbtools fuse training/generated --profile
# Compile and run your deterministic host replay from training/.
# Normal process exit writes training/counts.bin.
build/cargo/debug/gbtools fuse target/generated --counts training/counts.bin --limit 64 \
  --report groups.csv --test-header groups.h
~~~

The profile counts generated instruction visits. Keep identical input sources and a fixed replay. The count vector uses physical file order, lexicographic filenames and little-endian 32-bit counters. Only its length is validated. Without a profile each site has unit weight. The score is visits to the first instruction times the number of interior instruction boundaries. Ties keep source order. The limit is a group count. Always check the linked image against the target partition.

Each group has two to ten straight-line instructions. The pass recognizes a restricted set of register transfers, arithmetic, pair increments and decrements, WRAM access and fixed HRAM access. It lifts inline arithmetic from the runtime. It uses local register pairs with byte aliases and flags, allowing the target compiler to allocate physical registers and remove dead writes. The compiler can still spill locals. The pass excludes branches, unknown code and I/O, guards OAM-sensitive pair operations and ends a group at the first store.

### Runtime contract

Supply `int gb_fuse_reserve(GBContext *ctx, unsigned ticks)` from the target runtime. No always-true implementation is safe. Reject by returning zero without changing state if a whole group cannot be executed before the next observable boundary. A successful call must account for the exact ticks once, with device debt committed before any observer. The fast path commits its final store, register state and PC after the call. The adapter must leave registers and memory untouched. It must reject unsupported machine models, tracing, debugging, callbacks, modifications, active DMA, possible interrupts, pending EI, device events, frame boundaries and exhausted scheduler budgets. The runtime must have ordinary, stable WRAM and HRAM backing arrays on a single guest task. The pass may speculatively read these arrays before reservation.

A runtime without that contract should omit the pass. A rejecting adapter can be used to check ordinary fallback. For the host differential test only, `harness/fusion.rs` supplies a mock reservation and compares individual groups with upstream interpreter execution. Never link the mock into firmware.

### Verification

CTest also compiles a synthetic cartridge with fused groups. It checks speculative exits for unchanged state, compares successful arithmetic and memory effects with the interpreter and requires every selected test group to execute. Generated `groups.h` contains those same block bodies in a form that can be tested independently of dispatch. Keep it private. Test real target scheduling in separate full replays with varied slice lengths. Matching CPU tests cannot establish device timing on their own.

## Compact dispatch for flash-constrained targets

Use a fresh pinned generated project. This pass is independent of fusion and needs no new runtime hooks. If also using fusion, apply it after the fusion pass. It expects the generated project basename `cart` and GCC-compatible function aliases. Keep an untouched copy for validation.

~~~sh
cp -r generated original
build/cargo/debug/gbtools compact generated
build/cargo/debug/gbtools dispatch original generated cc
~~~

ROM dispatch uses a 256-entry array of 16-bit indices per emitted page. Pages that only dispatch to bank zero use handler indices directly. Other pages point to shared lists of bank and handler pairs. The last bank in each list has its high bit set. Missing addresses and wrong banks keep distinct fallback reasons and the original candidate count. RAM overlays retain their existing switch. Unexpected formats and oversized tables are rejected before updating files.

The pass also turns exact one-call wrappers into aliases of their shared body. This preserves callable entry points but merges function addresses. Use `--keep-wrappers` on platforms without GCC aliases or when distinct wrapper identities matter. Count linked bytes from the final image or sections, since summing symbol sizes double-counts aliases. Target speed can depend on flash cache behavior.

The differential dispatcher test compiles both C dispatch implementations against recording stubs and compares body identity and fallback metadata. It exercises every offset of every emitted page, one out-of-page address and banks 0 through 511 plus two high invalid values. The regular CTest also runs the compiled handlers on a synthetic cartridge. Keep real replay tests for full runtime validation.

## Profile eligible groups

With the same runtime requirements as the fusion section, an optional probe counts only visits that pass the group's register and address guards. It computes temporary register values, performs no writes to guest memory and leaves the original instructions in charge of all timing. A probe does not predict successful event-window reservation. Use a fresh host process with a fixed input replay and compare its guest state against the original.

~~~sh
build/cargo/debug/gbtools fuse training/generated --profile-eligible
# Build and run the host replay in training/ to create counts.bin.
build/cargo/debug/gbtools fuse target/generated --counts training/counts.bin --all --report groups.csv
build/cargo/debug/gbtools compact target/generated
~~~

`--all` selects every positive-weight group. Use `--limit N` instead to control code growth. No profile can establish the absence of unobserved code. All original instructions, guards and entry points remain available.

## Optional bounded loops and paired return checks

Run these passes on fresh pinned output in this order. Use a private copy of the generated runtime.

~~~sh
build/cargo/debug/gbtools fuse generated --counts training/counts.bin --limit 1024
build/cargo/debug/gbtools loops generated
build/cargo/debug/gbtools compact generated
build/cargo/debug/gbtools stops generated
~~~

The fusion pass writes back only altered register pairs and flags. For groups with no speculative exits it books time before computing results. The reservation function must preserve CPU registers, memory, banks and device state except for its internal cycle accounting.

The loop recognizer targets the pinned emitter's instruction comments and control flow. Use unmodified generated bodies, with only the preceding fusion pass. It checks bank, offsets and direct backedge. It is an optional code generator and requires **target implementations** of the following void functions. Every helper can decline by returning immediately. Keep the next original instruction at the entry PC.

| Function | Contract |
|---|---|
| gb_loop_copy8(GBContext *) | Copy forward from HL to DE, increment both, decrement C, reproduce DEC flags. Each taken trip costs 40 ticks. |
| gb_loop_copy16(GBContext *) | Copy forward, increment HL and DE, decrement BC, set A and flags from C OR B. Each taken trip costs 52 ticks. |
| gb_loop_stride(GBContext *) | Compare A with L. On inequality store B at HL and add DE to HL, keeping exact flags. Each taken trip costs 40 ticks. |
| gb_loop_poll(GBContext *) | Read LY at the original bus phase, compare with L and repeat while unequal. Each taken trip costs 28 ticks. |
| gb_loop_repeat(GBContext *, unsigned period) | After the first reservation, account for additional whole periods of a store-free loop only when the generated guard proves a fixed point. Leave the original final branch to execute. |

Only batch **taken** trips strictly within the same proven uninterrupted window as fusion. Account for all clocks, interrupt and debugger conditions, mapper boundaries, memory access timing, OAM corruption cases and device effects. Preserve sequential overlap and invalidate any video caches on writes. Run the exit iteration normally. With no such adapter, omit `loops`. The library deliberately has no permissive fallback.

The independent `stops` pass merges adjacent stop and single-step returns using a 16-bit union in the C runtime. Counters retain the original safepoint. This changes the in-memory context layout. Recompile **all** users of the header together, including tests, and avoid raw binary context dumps across builds. CTest exercises both counter modes and every pair of control bytes. The sole supported input is the pinned C emitter. Recheck the predicates and instruction templates before upgrading it.

## Inline safe execution windows

The optional `windows` pass runs last, after `stops`. It requires a matching scheduler adapter. It is independent of any cartridge, addresses of routines, or input profile.

~~~sh
build/cargo/debug/gbtools windows generated
~~~

Provide a zero-initialized `uint32_t safe_ticks;` member in GBContext and rebuild all users. A nonzero value certifies that execution is in a single compiled CPU dispatch session with plain DMG memory, no debugger, observers, DMA or disqualifying events and the same eligibility rules as fusion. Set it to zero everywhere else. Start a window with both its initial length and remaining ticks equal to the conservative distance to the first possible boundary. Charge elapsed ticks exactly once as initial minus remaining at synchronization. Clear both before ticking devices, before any side effect requiring observation, and before leaving dispatch. The scheduler owns any refresh. Never save, restore or share an open window across contexts.

This pass changes generated fusion reservations to use the remaining clock field directly. Existing runtime calls must consume the same budget. Loads and stores use ordinary WRAM and HRAM only with checked bounds and bank mapping. Pending EI, exact-boundary hits, I/O and unsupported addresses preserve the original timed calls. Local branches can skip alias re-entry after checking PC and bank. Generated entry labels must be valid without any additional prologue, and dispatch tracing and counters must be off in an open window.

The additional `--fixed-bank-zero` flag permits shortcuts for direct transfers and return continuations below 0x4000. Only use it if **every** open window guarantees bank zero there, including after mapper writes, and if ROM dispatch has no overlay or pre-dispatch behavior that would be bypassed. Omit this flag for mappers that can swap the lower ROM window. Only use fresh output of the pinned emitter. Without the matching scheduler integration omit this pass entirely.

The compiled synthetic tests check all 65,536 address values, two WRAM banks, both EI states and budgets from 0 to 19. Real replay validation against the previous scheduler, including short and irregular budgets, is still required.
