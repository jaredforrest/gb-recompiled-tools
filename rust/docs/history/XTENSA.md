# Rust Xtensa compiler and reproducibility

There are two independent questions. Can Rust regenerate the optimized native code exactly? Yes for all nine routines in this private reference. Can the compiler independently reproduce every optimized bank function from a ROM and profile? That remains open. The older layout includes 566 translated function bodies. The standalone compiler still makes different decisions about function boundaries, direct calls, dispatch, continuation points and fusion. It doesn't need these bodies to run.

## How the compiler works

* The Rust backend in compiler/src/xtensa.rs walks decoded cartridge instructions and emits windowed Xtensa assembly for the SDK assembler. It builds immediates without literal pools, keeps A, BC, DE, HL and flags in registers, removes dead writes and charges the taken or untaken instruction cost. Each block checks the remaining event budget. A failed guard resumes at an instruction boundary. Unknown opcodes, OAM-sensitive pointer changes, and accesses outside supported memory ranges exit the fast path.
* The standalone selector uses observed frequency and decoded backward edges, bounding each loop and avoiding existing bulk helpers. It emits separate fast paths spanning calls and returns, checks stack addresses and return values, and uses direct memory access only under guards. Fixed-window MBC3 switch sequences require valid HRAM and mapper addresses, a safe stack and a complete timing window. The runtime retains the existing DMG, 64-bank MBC3 acceleration restrictions. Other mapper configurations may run through fallback. No game address list or ROM-specific scene checks are needed.
* The rebank command reads native declarations and resume points from previously generated Rust bank sources. It rejects mismatched ROM hashes and unrecoverable exit sets. Use trusted matching inputs. The ROM digest checks identity and cannot authenticate a modified source crate. The tool copies Rust sources and manifests, then regenerates assembly from the ROM. It requires no previous assembly, library, object files, C++ compiler or C2Rust during this step. The original private bank sources were produced using the compatibility process in README.md.

## Rebuild in a fresh workspace

Use the absolute paths, patched SDK, simulator kit and toolchain versions in README.md and STANDALONE.md. The public-style source bundle excludes the private hardware seed, cartridge, generated banks, firmware and SDKs. Keep all generated artifacts private. These commands do not flash hardware.

Run the host steps first. Set OLD to a compatible private Rust cartridge crate, such as the cartest directory produced by scripts/generate. Skip the rebank command for an independent build.

```bash
set -eu
umask 077
unset HYBRID CARTRIDGE REPLAY_ROWS NATIVE NATIVE_TEST
mkdir -p private
ROM="$BASE/main/input.gb"
cargo test --manifest-path compiler/Cargo.toml --locked --offline
cargo test --release --locked --offline
rustc --edition 2021 -O scripts/check.rs -o private/check
bash scripts/profile "$ROM" "$KIT/host/keys.inc" private/profile
bash scripts/direct "$ROM" private/direct --profile private/profile 16000
bash scripts/rebank "$ROM" "$OLD" private/rebank
```

For a separate two-pass experiment use scripts/train in place of scripts/profile with a new profile directory. It compares the host state logs and records path attempts, progress and guest ticks. The measured selector increased total main replay work in the trial and is optional. NATIVE=0 disables native loops and cross-block paths in scripts/direct. It does not roll back other compiler changes.

Select direct or rebank below. Reuse the same build for both routes. Use fresh directories for each run.

```bash
export PATH="$ESP_RUST/bin:$PATH" RUSTC="$ESP_RUST/bin/rustc" KIT QEMU
mode=direct
export CARTRIDGE="$PWD/private/$mode"
bash scripts/xtensa "$CARTRIDGE"
bash scripts/native-check "$CARTRIDGE" "$BASE" "private/$mode-tests"
bash scripts/prepare "$BASE" "private/$mode-board"
(cd "private/$mode-board" && bash ../../scripts/build)
bash scripts/audit "private/$mode-board/dual"
bash scripts/run "$BASE" "private/$mode-main"
REPLAY_ROWS="$PWD/compiler/tests/data/alternate.inc" bash scripts/run "$BASE" "private/$mode-alt"
python "$KIT/verify.py" "private/$mode-main/run.log"
```

Compare each run separately. Exit 1 indicates a regression in total, p99 or peak work. Exit 2 indicates invalid or mismatched replay data. For exact equality compare every T and R line as well. Use scripts/compare-code with two board ELF paths to check all loadable executable sections including addresses and sizes.

```bash
private/check measurements/optimized-repro.trace "private/$mode-main/run.log"
private/check measurements/optimized-alt.trace "private/$mode-alt/run.log"
bash scripts/compare-code "$REFERENCE_ELF" private/rebank-board/dual/out/*.elf
```

## Matched 40 MHz builds

| Route and build | Slices | Total simulated ticks | p99 | Maximum |
|---|---:|---:|---:|---:|
| Main reference and rebank | 26,426 | 1,207,416,934 | 168,863 | 242,037 |
| Main direct | 26,426 | 1,239,399,405 | 169,733 | 254,972 |
| Alternate reference and rebank | 5,649 | 227,511,816 | 212,341 | 322,621 |
| Alternate direct | 5,649 | 237,105,317 | 201,751 | 259,746 |

The comparison uses the reproducible optimized Rust compatibility build. Main direct used 2.649% more total work, 0.515% more at p99 and 5.344% more at peak. Alternate direct used 4.217% more total work, 4.987% less at p99 and 19.489% less at peak. Both fail the strict no-regression gate. Main and alternate have 99 and 18 matching state and audio checkpoints respectively. These are sampled checks, not an exhaustive proof of hardware accuracy.

The standalone profile selected 16,000 sites, 25 native loops and 479 instructions in cross-block paths. The simulator ran the assembled code against the interpreter for 6,400 seeded cases, with 5,695 making progress. The nine reference routines passed 2,304 cases with 1,828 making progress. Tests check remaining cycle budget, PC, SP, registers, flags, WRAM and HRAM. Some cases intentionally require an immediate exit.

All nine rebank routines matched the previous assembly byte for byte. The two simulator images and complete replay logs matched their respective references. The dual-core board build had identical .iram0.vectors, .iram0.text and .flash.text bytes and addresses. That check excludes data and firmware metadata. The app used 2,674,448 bytes for rebank and 2,684,512 bytes for direct, excluding the mapped cartridge. Both passed the bootloader and application 40 MHz configuration audit with PM, Wi-Fi and Bluetooth disabled.

QEMU uses one core, internal RAM and checksum sinks with icount shift 2. Slice costs are simulated work. They cannot establish physical frame deadlines, energy, display latency, audio quality or performance elsewhere in the game. The board build preserves the existing display, controls and sound integration. No hardware was flashed.

## Dispatch and page layout

The standalone compiler keeps the dense dispatch table and aliases two adjacent 512-byte pages when a short backward branch crosses their boundary. Both pages must be in the same physical bank and mapping window, with at most 256 selected instructions combined. With a profile, adjacent sequential operations of equal positive frequency can share a run. Other page boundaries retain a separate entry. Static targets, hardware-sensitive operations and native exits still break runs. An unexpected entry inside a run takes the standard interpreter fallback. A conditional call now continues locally when untaken. A compiled callee can return directly to its caller only after the guarded continuation checks. Host stack depth remains bounded.

Guarded WRAM arithmetic and three-byte polling also changed. The poll recognizer matches the whole loop including its back edge and reconstructs the last completed iteration's register and flag state. Pending EI, an unsupported bank or insufficient time before a hardware event forces scalar execution. The exit iteration costs 72 guest ticks and each repeating iteration costs 76.

Run the optional host profile before switching to the ESP compiler. Use the original scripts/profile directory and the exact input rows. The host checks guest cycle and PC summaries against that profile. Address-level results should stay private.

```bash
bash scripts/dispatch-profile "$ROM" "$KIT/host/keys.inc" private/profile private/direct private/dispatch
head private/dispatch/ranked.txt
private/check measurements/optimized-repro.trace measurements/layout.trace --ranges > private/main.csv
private/check measurements/optimized-alt.trace measurements/layout-alt.trace --ranges > private/alt.csv
```

The CSV mode validates the checkpoints and produces one row per interval, using inclusive one-based slice numbers. Use the two-argument command separately to enforce the work gate. The bundle includes layout.csv and layout-alt.csv alongside the traces. The native.trace and native-alt.trace files are the preceding standalone version.

Outer lookups fell from 1,750,110 to 1,535,071 on the main host replay. The count excludes direct calls and the host omits Xtensa hooks. Compared with the preceding standalone compiler the paired simulator totals fell 0.201% on main and 0.151% on alternate. Main p99 fell 1.207% while alternate p99 rose 3.309%. The application grew by 13,840 bytes and has 461,216 bytes remaining. The main replay's largest deficit was checkpoint 28, slices 5,658 through 7,157. This section cost 5,577,212 ticks above reference, up from 5,108,844 in the previous version. Broadly removing entry points and forcing direct calls into bank-switch sequences both performed worse in trials.

The tested standalone archive SHA-256 was 8ebdee525c5f64133cf8e05dd2d219b2739249ef1404006c6b543ab727251b03. The emitted Xtensa assembly is unchanged from the preceding standalone version, so the native-only randomized results above are reused. The new layout was cross-compiled and tested with both full simulated replays and synthetic host tests.
