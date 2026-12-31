# Refactoring without losing performance

The reference for this work is the first standalone Rust compiler. Keep an unchanged source snapshot for each supported cartridge. The older comparison against the legacy generated program is separate.

## What changed

The guest interpreter, runtime, audio, PPU and cartridge modification code share a single machine layout in [state.rs](src/guest/state.rs). The game context, PPU state, audio statistics and persisted transfer records use the same definitions everywhere. Removing the repeated declarations and simplifying the flag code eliminated 1,724 lines from the guest modules. The compiler and test fixtures now use register names such as `cpu.hl.word` and `cpu.af.bytes().a`.

The layout remains compatible with the native Xtensa emitter. The compiler checks offsets and sizes when targeting the chip. AF, BC, DE and HL each own a transparent 16-bit word. Safe bytes() and bytes_mut() borrows expose named halves. The little-endian layout cast stays private to the register implementation. Tests round-trip every word for each pair. The interpreter and generated CPU now share flag unpacking. The interpreter treats every nonzero flag as true, while compiled code can pack normalized bits directly. The tests exhaust all 65,536 AF values and exercise noncanonical flag bytes.

## Reproduce the strict comparison

Follow the [toolchain instructions](README.md) first. Set ROM, SYMS, QEMU, ESP_RUST and INK_DRIVERS. OLD should name an extracted copy of the earlier standalone source. Use absolute paths. The two output trees and report directory must be new. All outputs are private.

```bash
set -eu
umask 077
mkdir -p private
cargo test --offline --locked --release --test state --test devices --test alu --test window
cargo test --offline --locked --manifest-path compiler/Cargo.toml
rustc --edition 2021 --test scripts/image-diff.rs -o private/image-tests
private/image-tests
nu scripts/refactor-build.nu "$OLD" "$ROM" "$SYMS" private/before
nu scripts/refactor-build.nu "$PWD" "$ROM" "$SYMS" private/after
nu scripts/check-refactor.nu private/before private/after private/comparison
```

Each side regenerates its own cartridge crate from the ROM and symbols. Both use the same controller rows. The comparison profile sets the Xtensa nightly option `-Zlocation-detail=file,column` on both builds. This retains file names and columns but omits line numbers in Rust caller locations. Moving declarations can otherwise change panic metadata, image checksums and boot-time log output. The standard build command is unchanged and retains full diagnostics. No executable bytes or counters are patched or removed from the comparison.

The check requires identical ROM digests, host training results, instruction maps, native assembly, bootloader, partitions, application binaries, ELFs and simulator flash images. It also compares every compiled function and native loop, checks the simulator checkpoints and requires every T counter to match. Image checksums are verified independently. The diagnostic tool can identify likely source-line records, but the strict check still compares the full binary. A difference stops the check. A function-level match by itself cannot rule out changes to a helper or literal pool.

For the normal build, use `nu scripts/compare-code.nu OLD.elf NEW.elf` and compile `scripts/image-diff.rs` with host rustc to inspect the remaining data differences. Run the resulting tool with two ELF paths and keep each corresponding .bin alongside its ELF. Different input hashes or toolchain versions can invalidate comparisons. Keep the SDK patch, IDF configuration, compiler version, drivers, symbols and route fixed.

## Scope of the guarantee

Identical firmware executes the same program on the same chip for the same inputs. This can establish that a particular change did not add runtime work. It cannot promise a deadline when the panel is busy, cache conditions change or interrupts occur. Simulator counters are useful regression signals. They are sensitive to execution phase and do not measure InkBoy wall time.

## Timer and serial changes

The timer in [timer.rs](src/guest/timer.rs) counts divider edges in batches. At overflow it resumes single-cycle execution through both the reload delay and the write collision window. The tests compare both paths through divider wraparound, changing TIMA values and pending reloads. Separate cases cover writes to DIV, TAC, TIMA and TMA. The serial implementation in [serial.rs](src/guest/serial.rs) updates the I/O page and interrupt flag before calling the host. Tests cover all control bytes, cancellation, restart and completion with both clock speeds. A disconnected internal transfer receives 0xff. These checks cover existing emulation behavior. They do not validate an external link cable.

Both files are included in the runtime module and use its raw context and I/O page. Keep the short borrows around callbacks and the explicit integer widths at timing-sensitive branches. The Xtensa optimizer can otherwise select different instructions.

## Memory bus and hardware synchronization

For the memory bus pass use the preceding timer, serial and register snapshot as OLD.
Run the focused host test without a ROM or ESP toolchain with the following command.

```bash
cargo test --offline --locked --manifest-path compiler/Cargo.toml --test bus
```

The test compiles the production guest modules with a synthetic 32 KiB cartridge in a separate process. The same fixture can run on the preceding snapshot by copying `compiler/tests/bus.rs` and all Rust case files under `compiler/tests/data/` there. It covers RAM banks and mirrors, wraparound at 0xffff, DMA contention, timer and interrupt deadlines, DIV access timing, cycle budget wrap, deferred CPU work, double-speed clock conversion, HDMA stalls, APU sample deadlines and a VBlank line boundary.

- [bus.rs](src/guest/bus.rs) routes memory accesses. Word reads and writes perform two ordered little-endian byte transactions, so each byte gets its own mapping and side effects. The shared synchronization macro expands at each call site to preserve Xtensa register allocation. Both address arguments represent the same CPU address. Keep them free of side effects.
- [timed_bus.rs](src/guest/timed_bus.rs) places the transaction between the leading cycles and the final tick.
- [cpu_window.rs](src/guest/cpu_window.rs) reserves and commits deferred cycles. A window belongs to one CPU context on the emulation core. Existing fast-path cartridge eligibility is unchanged.
- [deadlines.rs](src/guest/deadlines.rs) combines event limits and tracks deferred audio. [tick.rs](src/guest/tick.rs) advances devices in order, retaining separate CPU and system clocks.
- [sync.rs](src/guest/sync.rs) handles PPU synchronization, HDMA re-entry and wrapping cycle counters.

The runtime still uses raw pointers to mapped storage, mutable globals on the emulation core and the existing native ABI. A callback may re-enter the bus. Avoid holding a mutable reference to the whole context across it. Some integer widenings and duplicated fast-path accounting remain because removing them changed the linked machine code. Run the full comparison above after changes even when the host tests pass.

## DMA, interrupts and bank controllers

Use the memory bus snapshot as OLD when comparing this pass. The same focused `cargo test --offline --locked --manifest-path compiler/Cargo.toml --test bus` command now exercises the controller cases as well. For an independent before-and-after host check, copy only the fixture in `compiler/tests/bus.rs` and its case files into a disposable copy of OLD. Keep that copy's runtime unchanged.

- [dma.rs](src/guest/dma.rs) contains OAM bus contention, source reads, transfer progress and CGB general and HBlank DMA. A second OAM transfer starts after an eight-cycle delay. During that delay the first transfer can still advance. The contiguous WRAM path copies only complete bytes. Its unsafe copy assumes physically separate guest WRAM and OAM allocations.
- [interrupts.rs](src/guest/interrupts.rs) handles interrupt entry and HALT. The two stack writes happen on different cycles. The first can change IE and cancel entry. If the second targets IF, the previously sampled requests govern vector selection. The five sources retain their priority and the timed jump completes the 20-cycle sequence.
- [mbc.rs](src/guest/mbc.rs) selects ROM banks and handles controller writes for MBC1, MBC1M, MBC2, MBC3 and MBC5, including the existing RTC latch sequence. The shared external RAM offset calculation stays in `gbrt.rs` so Rust caller location data retains the same source file and placement in the linked image. The existing save format, RTC persistence, cartridge detection and native dispatch remain unchanged.

[Controller cases](compiler/tests/data/controller_cases.rs) exercise all 2,048 IME, IF and IE low-bit combinations, stack collisions, HALT behavior, 1,300 OAM cycle positions across two paths, restart and HBlank cancellation, both speed modes and all CPU addresses on four DMA source pages for both models. Bank tests use synthetic register values and five logical capacities including a 72-bank cartridge. They exercise mappings without reading cartridge assets.

The binary comparison applies to the selected ROM, symbols, toolchain and controlled profile. Synthetic cases cover additional controller behavior independently of the two replays. Neither test establishes universal accuracy against physical cartridges.

## PPU registers, timing and pixels

Use the DMA, interrupts and bank controller snapshot as OLD for this pass. Keep the same compiler versions, clock settings, external drivers and caller location profile as above.

In [ppu.rs](src/guest/ppu.rs), register reads use address matching. Palette data reads follow the visible mode. Writes follow the internal mode and can advance the index even when drawing prevents a data write. The scheduler uses ScanlineStep to describe transitions. The STAT interrupt edge and the mode observed by the CPU can occur on different dots. Keep those events separate.

The whole-line renderer reads latched registers. It borrows mapped VRAM and OAM only after trace callbacks, decodes tiles in runs and keeps the raw background color for sprite priority. The window starts at WX minus seven, including partial tiles on the left. Sprite selection stops after ten vertical matches. Stable horizontal sorting preserves OAM order on ties. A transparent pixel leaves the next object eligible. An opaque pixel hidden by the background still claims that position.

The live renderer retains dot timing, fetch stalls, dirty rows and cached line transfers. The guest ABI, global caches and some hot loops still use raw pointers. Several expressions retain widened integers and specific formatting. Changing their widths or moving checked indexing can change Xtensa instructions or linked panic locations. Recheck complete images after editing them.

Run the focused checks from the project root.

```bash
cargo test --locked --offline --manifest-path compiler/Cargo.toml --test bus
cargo test --locked --offline --release --test window
```

[PPU cases](compiler/tests/data/ppu_cases.rs) check the OAM mode edges, a mid-line palette change, LCD disable, LY writes, both palette ports, all 256 WX values and overlapping sprites. Two deterministic fingerprints cover 2,048 synthetic rows per model, including window state. These values came from the previous runtime. Run the same fixture on OLD before changing a fingerprint. The separate window test compares batched and individual scanlines across 120 settings. These tests check regressions against the previous implementation. A hardware accuracy claim would require an independent reference.

## Audio channels and mixing

For this comparison, use the PPU snapshot as OLD. Keep the same controlled build profile on both sides. Run the focused test without cartridge assets.

```bash
cargo test --release --locked --offline --test audio
```

Copy [tests/audio.rs](tests/audio.rs) and [tests/audio/streams.rs](tests/audio/streams.rs) into a disposable copy of OLD to run the same vectors against the earlier implementation. The fixture compiles the production module and captures its output in memory. The sample stream test owns the single global output buffer. The other tests use independent local APU states.

[The APU](src/guest/audio.rs) keeps the existing state layout for save files and the runtime ABI. Its shared oscillator timer advances the two pulse channels and the wave channel. An 11-bit frequency bounds the period away from zero. The noise oscillator advances a shift register with an optional short feedback tap. The DIV frame sequencer clocks length counters, sweep and envelopes at different rates. Sweep checks for overflow again after updating the shadow frequency. Envelope period zero reloads the timer without changing volume.

The reference mixer routes four channels to stereo, applies each side's gain and updates filter history before clipping. The InkBoy block mixer records changes in amplitude at sample boundaries. Its mono shortcut requires equal routing, gains and filter histories. Both output paths retain the existing integer arithmetic. The output rate conversion uses 625 input time units per stereo frame and 882 per mono sample.

The stream test varies routing, gain, wave level, noise mode and block size over 968,512 guest cycles. It compares oscillator positions and sample phase at all 512 boundaries. It checks the fingerprints of 10,183 stereo frames and 7,215 mono samples against OLD, including the unfinished output window. A second calculation uses interval overlaps to check every mono sample independently of the production resampler. Other tests exercise duty patterns, wave nibbles, PCM reads, both DIV speeds, channel length expiry, 256 envelope cases and sweep overflow.

Some low-level operations remain intentional. The block mixer uses an initialized prefix of a fixed buffer and direct reads from the pulse duty table. Keep the pulse position within 0 through 7. The runtime owns mutable output globals on the emulation core. Changes to argument types, expression widths or the columns of checked accesses can affect the linked image. Run the strict comparison before accepting a cleanup. Byte equality establishes continuity with the reference build. These tests do not measure analog speaker output or establish independent DMG hardware accuracy.

## CPU interpreter

Use the APU snapshot as OLD. Run the focused test without any cartridge assets.

```bash
cargo test --offline --locked --manifest-path compiler/Cargo.toml --test bus
cargo test --offline --locked --release --test alu --test state
```

To check the old runtime independently, copy the current compiler/tests/bus.rs and compiler/tests/data/interpreter_cases.rs into a disposable copy of OLD and run the first command there.

[The interpreter](src/guest/interpreter.rs) matches all 256 byte values explicitly, including the eleven unused opcodes. It uses the existing [ALU](src/guest/alu.rs) and split flags, packing them for PUSH AF and masking the low nibble on POP AF. An exhaustive [decoder](src/guest/interpreter/decode.rs) routes instructions to inlined families with direct register operands. Conditional branches evaluate their condition after reading the operand. A taken transfer ends the session. A timed helper consumes its own cycles, leaving only the remainder for the final tick. The CB decoder latches HL before a bus access. BIT reads memory without writing it back.

The [profile script](scripts/profile) instruments a private copy at INTERPRETER_FETCH_HOOK. It checks for one recording site. Keep the hook after the RAM stub checks and before the HALT bug fetch. This preserves which instructions enter the profile.

[Interpreter cases](compiler/tests/data/interpreter_cases.rs) exercise 8,027 single steps. Each page uses all 16 initial flag combinations except that each unused base opcode runs once. Per-page fingerprints record CPU state, elapsed cycles and selected memory destinations from OLD. Separate assertions cover the accumulator ALU groups, conditional timing, all CB results and flags, the HALT bug, a DIV read crossing a counter boundary and a three-instruction session across cycle wrap. These are regression checks with synthetic inputs. They do not establish hardware accuracy for every possible input.

The native entry point still uses a raw context pointer because guest callbacks can re-enter the runtime. Some widened expressions preserve the existing Xtensa instruction selection. Rebuild both sides and compare the complete images before changing these paths.

## Core runtime

Use the interpreter snapshot as OLD and the same parity profile described above. Run the focused runtime suite without cartridge assets.

```bash
cargo test --offline --locked --manifest-path compiler/Cargo.toml --test bus
```

For the baseline check copy compiler/tests/bus.rs and compiler/tests/data/runtime_cases.rs into a disposable checkout of OLD and run the same command. The [runtime cases](compiler/tests/data/runtime_cases.rs) exercise fallback accounting, code changes in writable memory, HALT across counter wrap, STOP wakeup, display deadlines, stack access timing and RTC records. Both signed stack-pointer operations run through all 65,536 combinations of low byte and displacement.

The [scheduler](src/guest/scheduler.rs) owns cycle budgets and interrupt sampling. [Dispatch](src/guest/dispatch.rs) commits deferred native cycles before interpreter fallback. [RAM execution](src/guest/ram_exec.rs) checks the current bytes of writable stubs. [Timed CPU operations](src/guest/cpu_timing.rs) keep stack bus accesses in order. Keep the widened signed arithmetic and branch order when checking binary parity. Equivalent Rust expressions can change Xtensa operand selection.

The source files share the existing gbrt module through include! to preserve names and ABI. Context management, video and OAM access, trace and accounting, snapshot I/O and RTC encoding have separate files. Native entry points still use raw pointers. The optimized loops, ABI definitions and some serialization remain in gbrt.rs.

Compare the complete board and both simulator builds, including the merged replay images. An identical image can reuse its QEMU replay. Compare counters and checkpoints on each route. These checks establish regression parity for this profile. A physical board is required to measure real frame deadlines.

## Accelerated execution loops

Use the core runtime snapshot as OLD with the same compiler and location profile. The generated entry points and calling convention are unchanged. The loop source files share the gbrt module and its single CPU window. The compiler recognizes the guest sequences in compiler/src/pages.rs and compiler/src/patterns.rs.

- [Copy and stride](src/guest/copy_loops.rs), [bulk operations](src/guest/bulk_loops.rs) and [interleaved transfers](src/guest/transfer_loops.rs) check memory bounds before taking cycles. A forward copy may read a preceding write. Preserve that order when the ranges overlap.
- [Polling](src/guest/poll_loops.rs), [constant polling](src/guest/constant_poll.rs) and [counter loops](src/guest/counter_loop.rs) retain their separate sampling times and run budgets. [Fixed point detection](src/guest/fixed_point.rs) compares registers, WRAM and HRAM inside one reservation. Device synchronization invalidates the sample.
- The legacy cartridge-specific guards are isolated in legacy_loops.rs and sprite_loop.rs. Generic loop recognition remains separate. The 64-bank shortcut relies on s3_enter validating the cartridge and controller first.
- gb_loop_repeat and sys_rows remain in gbrt.rs. Moving their variable divisors also moves Rust panic location records into other source files and changes the flash image. Some widened predicates and raw pointer operations remain for binary compatibility. The tests call helpers with compiler-valid inputs.

Run the asset-free checks from the project root.

```bash
cargo test --offline --locked --manifest-path compiler/Cargo.toml --test bus -- --nocapture
```

[Loop tests](compiler/tests/data/loop_cases.rs) cover 960 cases for ten loop bodies, 120 row cases, 342 LY checks and ten snapshot cases. They compare accelerated state to scalar execution with explicit cycle expectations. A rejected page crossing must leave the state unchanged. The LY expectation follows the local DMG model, which advances LY one dot before the end of a visible line. This assumption needs independent hardware validation. The tests exercise helpers directly and do not prove recognizer coverage or full-game correctness.

For an independent interpreter check use local 32 KiB serial test cartridges. The optional [serial runner](compiler/tests/data/serial_rom.rs) starts a fresh process per file and requires a passing serial result within 1,800 slices. These small cartridges do not enter the native 1 MiB MBC3 path.

```bash
GB_SERIAL_ROMS="/path/to/instr_timing.gb:/path/to/01-special.gb" \
  cargo test --offline --locked --manifest-path compiler/Cargo.toml --test bus -- --nocapture
```

For this pass both snapshots passed the following ROMs, identified by SHA-256.

| Test | SHA-256 |
| --- | --- |
| instr_timing | 646067b3d6c79fda810e9c3f1cb7c0efd5abb0a7ac06437c54e65720c15d9925 |
| 01-special | fe61349cbaee10cc384b50f356e541c90d1bc380185716706b5d8c465a03cf89 |

To compare against OLD copy compiler/tests/bus.rs and compiler/tests/data/{loop_cases,serial_rom}.rs into a disposable copy of OLD. Use the same two commands. For firmware parity compare all three targets and both merged flash images. This pass reused the previously recorded QEMU traces after verifying both images byte for byte.
