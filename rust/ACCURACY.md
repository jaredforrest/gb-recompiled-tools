# DMG accuracy checks

See [DMG hardware tests](HARDWARE_TESTS.md) for the separate display, sound, DMA and interrupt checks and known failures.

The execution-loop snapshot preserved the old program exactly. This revision intentionally changes its DMG behavior. Retain the earlier snapshot for comparison. The two firmware binaries and their gameplay digests should differ.

## Reproduce the external tests

Use Linux on a little-endian host with the Rust setup in README.md, Nushell 0.117, Git, GCC, CMake, Ninja, GNU Make and GNU coreutils (including `timeout`). The dependency directory must be outside the source archive. Run from the project root. Use a new result directory each time.

```bash
set -euo pipefail
umask 077
deps=$(mktemp -d)
fetch_test_source() {
  local dst="$deps/${1##*/}"
  git init -q "$dst"
  git -C "$dst" fetch -q --depth=1 "https://github.com/$1.git" "$2"
  git -C "$dst" checkout -q --detach FETCH_HEAD
}
fetch_test_source retrio/gb-test-roms c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15
fetch_test_source Gekkio/mooneye-test-suite 31510e12eea6286d36eea060a6adde755e1067aa
fetch_test_source LIJI32/SameBoy ea667ad79aa28409f034b1fd6da7304e1844750d
fetch_test_source vhelin/wla-dx a8880e7427b7ca5e58f1c780d9fce209dc8edc72
cmake -S "$deps/wla-dx" -B "$deps/wla" -G Ninja -DCMAKE_POLICY_VERSION_MINIMUM=3.5
cmake --build "$deps/wla" --target wla-gb wlalink -j4
PATH="$deps/wla/binaries:$PATH" make -C "$deps/mooneye-test-suite" -j4
nu scripts/check-accuracy.nu "$deps" "$deps/results"
```

The command records revisions, runs eight deterministic seeds against the local SameBoy shared library, and tests the public ROMs in isolated processes. Keep the results directory in place to run another seed with `"$deps/results/build/differential" 12345`. SameBoy and WLA-DX are external test tools. Neither ships on the board.

- [Blargg](https://github.com/retrio/gb-test-roms) supplied 11 individual CPU tests, their combined ROM and instr_timing. The runner requires the passing serial text.
- [Mooneye](https://github.com/Gekkio/mooneye-test-suite) supplied all 75 acceptance ROMs. The suite checks the final LD B,B and JR loop with the register signature or a complete serial signature. A single serial byte is insufficient. The target represents DMG ABC. Nine other-model tests for DMG0, MGB and SGB variants also ran. Their negative signatures are reported separately. Errors and timeouts fail the run.
- [SameBoy](https://github.com/LIJI32/SameBoy) runs in DMG-B mode. Each seed covers 1,024 sequences of 128 steps. Compare AF including flags, BC, DE, HL, SP, PC, all 8 KiB of WRAM and elapsed clocks after each instruction. Run timer reads and writes via guest instructions with all four TAC rates. A separate phase sweep polls SC at 64 machine-cycle offsets after resetting DIV. Another 65 checks compare reads after writes to unused ports and TAC. SameBoy counts half T cycles. The Rust runner checks this conversion on every step.
- The random generator restricts memory and stack operands to valid WRAM and confines relative and absolute branches to ROM0. It covers 203 unprefixed opcode values and all 256 CB operations for these seeds. The LCD is off for SameBoy comparisons. A failure prints a seed and location or a serial phase. Rerun the entire seed to reproduce it. This comparison does not establish display, sound, bank switching or whole-game equivalence.

## Findings

The earlier build passed all 13 Blargg runs and 63 of 66 applicable Mooneye tests. All 66 now pass. All nine non-target tests report failure signatures on this DMG configuration. The tests above exercise the host runtime, primarily interpreter fallback. The simulator check below covers compiled execution.

| Previously failing test | Correction |
| --- | --- |
| unused_hwio-GS | Unmapped ports return FF and the upper five TAC bits read high. |
| boot_hwio-dmgABCmgb | The pulse 1 channel remains active at zero volume. The DMG skip-boot path advances only the PPU by 4,096 dots from its reset state. The model enters line 153 at dot 452 with LY reading zero. |
| boot_sclk_align-dmgABCmgb | The normal internal DMG serial clock uses the low eight DIV bits when scheduling completion. Previously a transfer always waited 4,096 clocks. SameBoy independently exposed the late completion in the earlier build. |

The boot handoff follows the [published post-boot model](https://github.com/ArthurReboulSalze/RetroRecomp/blob/main/docs/UPGRADES.md) and the local acceptance measurements. The register test samples at specific times and permits a range of starting phases. Passing it cannot establish the exact boot dot. Serial completion is still modeled as a byte event. External clock, in-flight divider changes, link cable behavior and CGB timing need separate tests.

## Validate compiled gameplay

Use the environment and private inputs described in README.md and REFACTOR.md. The following runs both simulator routes and compares each checkpoint to the corrected runtime with generated ROM regions disabled. The host still uses the shared runtime and its RAM helpers. Keep the source, emulator and test inputs fixed.

```bash
mkdir -p private
nu scripts/refactor-build.nu "$PWD" "$ROM" "$SYMS" private/corrected
for route in main alternate; do
  nu scripts/scalar-replay.nu "$ROM" "compiler/tests/data/$route.inc" >"private/$route.scalar"
  grep -qx COMPLETE <(tr -d '\r' <"private/corrected/$route/run.log")
  diff -u <(grep '^R ' "private/$route.scalar") \
          <(grep '^R ' "private/corrected/$route/run.log" | tr -d '\r')
done
```

Checkpoints include elapsed guest cycles, sample count, PC, a cumulative CPU, memory and framebuffer digest, and a mono audio digest. Inputs were identical across versions. The changed boot phase shifts the gameplay timeline and changes which regions the compiler selects. Compare corrected replay digests against the corrected host. Comparing work against the old timeline is descriptive only.

The following experiment applies to the previous revision. It isolates the running cost of the bus and serial changes. Use OLD for the previous execution-loop snapshot. Copy its two files into a disposable private build only. The corrected handoff, trained regions and assembly stay fixed. Never flash this control build.

```bash
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
mkdir private/control
cp -r private/corrected/game private/control/game
cp "$OLD"/src/guest/{bus,serial}.rs private/control/game/src/guest/
rustc --edition 2021 scripts/check.rs -o private/check
status=0
for route in main alternate; do
  REPLAY_ROWS="$PWD/compiler/tests/data/$route.inc" \
    nu scripts/run.nu "$ROM" private/control/game "private/control/$route"
  private/check "private/control/$route/run.log" "private/corrected/$route/run.log" || status=$?
done
test "$status" -eq 0
```

The enforced 40 MHz frequency is checked in the firmware. QEMU measures simulated CCOUNT deltas around play_slice. The board build includes InkBoy hardware drivers. The simulator uses scripted input and audio hashing. It cannot measure physical flash stalls, panel scans, speaker output, scheduling on two cores or power draw.

## Historical measurements before the sound, DMA and display corrections

The selected corrections passed all 99 main and 18 alternate checkpoints against both the corrected host and the controlled build. No tested variant passed the strict work check on both routes. Expect the final command above to return a nonzero status when reproducing these results. The checker still rejects any increase in total, p99 or peak work.

| Route | Control total | Corrected total | Control p99 | Corrected p99 | Control peak | Corrected peak |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Main | 1,174,822,375 | 1,175,128,301 | 147,479 | 147,285 | 245,859 | 249,121 |
| Alternate | 220,850,844 | 220,557,508 | 142,902 | 142,703 | 244,370 | 244,372 |

Two additional experiments moved display reads earlier, one also prioritizing WRAM over external RAM. Both favored one route while increasing the peak by over 7% on the other. The selected version had the smallest worst-case percentage increase across both routes and all three metrics. It keeps existing hot-path ordering for WRAM and display reads. The only remaining ordering change checks audio before the CGB palette registers.

The previous execution-loop snapshot had 2,899,008 application bytes. The selected firmware occupies 2,863,280 bytes and leaves 282,448 bytes in the application partition. This includes differences in profile selection after correcting the boot state.
