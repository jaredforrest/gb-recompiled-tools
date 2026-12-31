# DMG hardware tests and timing corrections

The Rust runtime and its generated code target the monochrome Game Boy. These checks use the pinned SameBoy DMG-B core and Blargg cartridges as independent references. Neither the reference library nor the test cartridges ship in the firmware.

## Run the checks

Follow [the dependency setup](ACCURACY.md#reproduce-the-external-tests) on Linux. Keep the external sources and private cartridges outside the source tree. Use a fresh results directory for each run. The hardware command needs only SameBoy and gb-test-roms. The general accuracy command also needs the Mooneye build.

```bash
cargo test --locked --offline --manifest-path compiler/Cargo.toml
cargo test --release --offline --locked
rustc --edition 2021 --test scripts/check.rs -o "$deps/check-tests"
"$deps/check-tests"
nu scripts/check-accuracy.nu "$deps" "$deps/accuracy"
nu scripts/check-hardware.nu "$deps" "$deps/hardware"
```

The strict hardware command currently returns **1** for an inconclusive standalone OAM test. Check `summary.txt`, `roms.jsonl`, `revisions.txt` and the individual probe logs. A zero exit requires final passing results for every original cartridge and no differences in the probes. The Rust driver returns 2 for process errors, host timeouts and missing probe summaries. Build and setup errors also stop the script. A single probe such as `"$deps/hardware/build/hardware" aligned` prints differences. The Rust driver enforces the comparisons.

## Results

| Blargg cartridge group | Earlier Rust pass / fail / inconclusive | Corrected Rust | SameBoy |
| --- | --- | --- | --- |
| dmg_sound | 2 / 9 / 2 | 13 / 0 / 0 | 13 / 0 / 0 |
| mem_timing-2 | 4 / 0 / 0 | 4 / 0 / 0 | 4 / 0 / 0 |
| oam_bug | 8 / 0 / 1 | 8 / 0 / 1 | 8 / 0 / 1 |

Combined cartridges overlap the individual tests. The harness requires the DE B0 61 signature and final status at A000. NO_RESULT means no final status in 12,000 Rust slices or SameBoy frame calls. Both engines start with manually initialized DMG registers.

The standalone `7-timing_effect.gb` writes verbose diagnostics through the end of external RAM at BFFF. The writer continues into the program in WRAM at C000. Both original runs filled the output buffer and retained status 80. The combined OAM cartridge passes all eight cases. A separate diagnostic in `tests/accuracy/device_suite.rs` checks the output routine and changes one equal-duration store into a load in a disposable copy, holding the text cursor at A004. The saved AF is restored by the writer. The corruption instructions, CRC and pass/fail code are unchanged. Both engines passed this diagnostic. It never replaces the original result or modifies the input file.

## What changed

### Sound

Power cycling retains DMG length counters and wave RAM. While power is off the length registers remain writable. Length enabling and simultaneous triggers now account for the extra clock. Sweep handles zero shift overflow, the shadow frequency and clearing negate after subtraction. Channel 3 latches the pending fetch interval across frequency changes. Its initial fetch delay, two-dot CPU access window and retrigger corruption apply in the same oscillator phase in both mixers.

All 16,448 NR52 activity samples and all 16 wave bytes matched. The unit tests check the initial access window and compare block mixing against scalar mixing plus an independent mono resampling calculation. The stream digests were refreshed after the six-dot trigger delay changed output. These tests do not establish analogue waveform or speaker fidelity.

### DMA

The first DMG byte commits five CPU clocks after the runtime's FF46 write point. Subsequent bytes commit four clocks apart. The final source byte remains on the bus for one machine cycle. Restarts suspend the old copy. The HRAM wait shortcut now issues the store at the same point as the interpreted instruction.

Seven transfers including six restarts matched all 2,282 snapshots, down from 1,568 differences. Guest reads from C123 and FE00 during DMA matched at 165 delays per address. Previously 160 C123 reads differed. The banked and contiguous copy paths also have dot-by-dot tests. Mooneye startup, restart and duration checks passed.

### Display and interrupts

The bus samples LY and STAT separately from the internal interrupt and access-control events. LCD enable has its own strobe. Palette writes briefly expose the OR of the old and new values. The renderer latches the low three scroll bits during transfer startup. The compiler and interpreter share timed bus helpers. Both the incremental renderer and its batched pixel path use the fine-scroll latch.

Each run compares 136 rows of 160 pixels. LDH instructions begin at 68 offsets spaced four dots apart for each register. The baseline differed on 41 palette rows and 40 scroll rows. All six corrected runs matched, including neutral HRAM writes, separate alignment on the preceding STAT mode 3 edge, and LCD enable via guest code. Each run samples LY and the low three STAT bits 15,232 times. Additional guest LDH reads compare both ports at 114 instruction offsets across all eight fine-scroll settings. All 1,824 reads matched. The generated page test compares one synthetic register sequence at 114 offsets against the interpreter. This covers fine scrolling over a repeated tile. Coarse changes across different tiles, window and sprite conflicts, every dot phase and all register combinations remain outside this proof.

Interrupt dispatch matched all 781 enabled pending mask combinations on vector, priority, stack, IF and 20-clock entry. Timer interrupt entry matched at all 256 combinations of TAC rate and delay. The separate accuracy suite retained its 13 Blargg CPU passes, 66 applicable Mooneye passes and 1,048,576 differential CPU steps.

## Reproduce the performance check

Use the pinned ESP-IDF, Rust and QEMU configuration in [README.md](README.md). Supply your own ROM and symbol map. Keep the build directory private. Run from the source root.

```bash
mkdir -p private
nu scripts/refactor-build.nu "$PWD" "$ROM" "$SYMS" private/current
nu scripts/check-replay.nu "$ROM" private/current
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
nu scripts/native-check.nu private/current/game "$ROM" private/native
```

The build script trains on the main input sequence and creates the board application and two simulator images. Follow progress with `tail -F private/current/{main,alternate}/run.log`. The replay checker validates the ROM digest, audits the board build and checks complete simulator logs at 40 MHz against a host run with generated ROM code disabled. Each checkpoint covers guest cycles, sample count, PC, cumulative CPU, memory and framebuffer digest, and the rolling mono digest. The host shares runtime code with the compiled game. SameBoy and the public cartridges supply separate evidence.

Use `rustc --edition 2021 scripts/check.rs -o private/check` and `private/check --summary private/current/main/run.log` for one completed route. Use `private/check old.log new.log` only for builds expected to have identical guest and audio checkpoints. That strict command still rejects any increase in total, p99 or peak work. Changes to audio and LCD behavior make the older digests unsuitable as correctness targets.

## Simulator results at 40 MHz

| Route and build | Total work | p99 | Peak |
| --- | ---: | ---: | ---: |
| Main · Earlier | 1,175,128,301 | 147,285 | 249,121 |
| Main · Current | 1,278,231,764 | 222,914 | 279,005 |
| Alternate · Earlier | 220,557,508 | 142,703 | 244,372 |
| Alternate · Sound only | 220,720,411 | 143,349 | 244,374 |
| Alternate · Sound and DMA | 221,170,032 | 145,155 | 244,438 |
| Alternate · Current | 226,361,707 | 147,436 | 239,925 |

The main route covers 26,426 slices and 99 checkpoints. The alternate covers 5,649 slices and 18 checkpoints. Both compiled replays matched their respective corrected host at every checkpoint. The main route used 8.77% more simulated work overall, 51.35% more at p99 and 12.00% more at peak. The alternate used 2.63% more overall and 3.32% more at p99. Its peak fell 1.82%. Main intervals 73, 74 and 72 had the largest total increases. The number of main slices above 200,000 simulated counts rose from 55 to 344. That threshold is descriptive and has no physical deadline interpretation.

The earlier measurements used the previous hardware-test snapshot. For the two intermediate alternate runs, keep its generated crate and assembly in separate disposable copies. Copy the current src/guest/audio.rs into both. In the second copy also use the current dma.rs and ram_exec.rs and apply only the FF46 startup delay change from bus.rs. Run each with the same alternate input rows and the previous compiler. The sound-only run added 0.074% total work. Sound plus DMA added 0.278%. Each matched its corresponding host build. The remaining change includes LCD timing, new compiler bus calls, differences in execution phase and a fresh training pass. These data cannot isolate the PPU cost alone.

The current board image is 2,590,720 bytes, down from 2,863,280 bytes. Sharing the timed bus routines keeps the image within the unchanged 3 MiB app partition with 555,008 bytes free. Both bootloader and application configuration passed the 40 MHz audit. The simulator counts work around play_slice. It omits physical InkBoy panel transfers, I²S output, flash contention and two-core scheduling. It cannot establish a real frame deadline. No firmware was installed.

The separate native-path check compared all 21 selected Xtensa paths to the Rust interpreter over 5,376 starting states. Of those, 4,819 ran a nonempty path. It also tested rejection at the cycle budget boundary. Guest ticks, PC, registers, flags, WRAM and HRAM matched. This provides coverage of the selected paths only.
