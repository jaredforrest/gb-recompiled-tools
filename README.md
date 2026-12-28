# Standalone Rust recompiler for InkBoy

See [the 40 MHz cache and dispatch experiment](CACHE15.md) for measured frame deadlines, sprite reuse and reproduction instructions.

See [the DMG hardware report](HARDWARE_TESTS.md) for the latest sound, DMA, display and interrupt results and how to reproduce the 40 MHz checks.

See [the accuracy guide](ACCURACY.md) for DMG corrections, independent tests and replay validation.

See [the Rust refactoring guide](REFACTOR.md) for the current layout and strict performance comparison.

This experimental DMG benchmark builds on [GB Recompiled](https://github.com/arcanite24/gb-recompiled). The compiler and guest runtime are Rust. The compiler emits Rust and native Xtensa assembly. The board and simulator now enter Rust directly via app_main. Bash scripts orchestrate builds. No command here flashes a device.

## From cartridge to executable code

On Linux use Bash, GNU coreutils, GNU awk, sed, diff, Cargo and host Rust (tested with 1.98.1). The host compiler builds offline. Keep input files, generated crates, logs and binaries private. Use fresh output directories. Run from this repository root.

```bash
set -eu
umask 077
mkdir -p private
ROM=/absolute/path/game.gb
SYMS=/absolute/path/entries.sym
cargo test --offline --locked --manifest-path compiler/Cargo.toml
cargo test --offline --locked --release
bash scripts/standalone "$ROM" "$SYMS" private/game
bash scripts/verify-standalone "$ROM" "$SYMS"
```

Supply code entry points only. Use hexadecimal physical bank and CPU address, then an optional label. Semicolon comments are allowed. Filter data labels out of full RGBDS symbol dumps. The optional hram_dma label identifies the RAM destination of a supported DMA routine. The generator locates its unique source in ROM and the runtime checks the live bytes before using it.

```text
00:0100 Entry
01:4000 BankOneEntry
```

The host runs the Rust interpreter to obtain frequencies and indirect targets. The default deterministic joypad sequence is compiler/tests/data/main.inc. To change training, pass another file as argument four of scripts/standalone. Each line has the form `{360,0,0},` with slice count, key mask and repeat period. Training never supplies operands or substitutes observed register values. Rust walks fallthrough and direct branches inside each bank, partitions sites by symbol, ranks sampled addresses within a 22,000-site target and discovers native loops. Static compilation remains selective. Missing code and invalid fast-path conditions go through timed runtime paths. This prototype retains the existing optimized 1 MiB MBC3 type 0x13 guard. Other cartridges can fall back to the interpreter. The site budget cannot guarantee a binary fits every ROM.

Inspect private/game/functions.txt, sites.txt, src/guest/cartridge.rs and xtensa/cart_funcs_native.S. The verification script independently reconstructs the crate twice from a source allowlist and compares every output. There is no bank-source importer, generated-source template or previous-build requirement. The private symbols used for the benchmark were reduced once from the earlier function index to 565 ROM addresses and one DMA destination. They contain no code or lists of instructions. The repository includes no game symbols.

## ESP32-S3 toolchain

Use a dedicated ESP-IDF v5.4.2 checkout with submodules. From the Rust project root run `git -C "$IDF_PATH" apply "$PWD/firmware/idf-5.4.2-40mhz.patch"` once on a clean SDK. This enables 40 MHz selection and sets the second-stage bootloader CPU clock. Install and export IDF for esp32s3 with Xtensa GCC esp-14.2.0_20241119, Python, Ninja and CMake. Use the IDF Python environment, with the host Rust compiler still first on PATH. The SDK, linker, libc, InkBoy drivers and the external ink_clock bootloader hook are still required for hardware. They contain C. The simulator only needs the SDK and toolchains.

For Linux x86-64 install both archives from [esp-rs v1.100.0.0](https://github.com/esp-rs/rust-build/releases/tag/v1.100.0.0) into one fresh prefix using each extracted install.sh with --prefix and --disable-ldconfig. Check SHA-256 first.

```
5a9fad3e2f842dd72719e47e38d58d76dfb8e26074c641083e02d7f66a340a0c  rust-1.100.0.0-x86_64-unknown-linux-gnu.tar.xz
bec4a2e7d914c237391f9dda1f530975d92fda6fb15b3c7ccc3053cb116f9d4e  rust-src-1.100.0.0.tar.xz
```

Set ESP_RUST to the bin directory of the Espressif Rust installation. Set QEMU to an absolute path to Espressif qemu-system-xtensa (tested with esp_develop_9.2.2_20260417). Include its shared libraries in the loader search path.

```bash
export ESP_RUST=/absolute/path/esp/bin
export QEMU=/absolute/path/qemu-system-xtensa
export IDF_COMPONENT_MANAGER=0
bash scripts/run "$ROM" private/game private/main
REPLAY_ROWS="$PWD/compiler/tests/data/alternate.inc" \
  bash scripts/run "$ROM" private/game private/alternate
bash scripts/native-check private/game "$ROM" private/oracle
```

The single-core 4 MiB simulator embeds the ROM. Each run.log contains T rows with CCOUNT differences and R rows with guest cycles, samples, PC and cumulative state and mono checksums. QEMU instruction counting is a reproducible proxy for work. It cannot establish ESP32-S3 timings, audio quality, power or the display refresh rate. The simulator excludes physical I/O. A native test compares randomized starting states with interpreter execution and requires a nonempty set of native paths.

## Dual-core InkBoy target

Use Waveshare ESP32-S3 ePaper 1.54 V2 drivers. INK_DRIVERS must contain components/{epd_fast,game_audio,ssd1681_fast,ws154_pins} and bootloader_components/ink_clock. The manifest pins every external file used here. No main, generated or game folder is read from this dependency path.

```bash
export INK_DRIVERS=/absolute/path/hardware-dependencies
manifest="$PWD/firmware/board/drivers.sha256"
(cd "$INK_DRIVERS" && sha256sum --check --quiet "$manifest")
bash scripts/firmware "$ROM" private/game private/board board
bash scripts/audit private/board
```

The board build reserves 3 MiB for the app and maps the ROM from a dedicated gbrom partition at 0x310000 after SHA-256 verification. The layout conflicts with the original filesystem. Do not install over existing firmware or storage. A separate verified full backup and permission are needed before changing a device. The benchmark checks both clocks against the timer, uses a separate panel task, transfers packed rows through three buffers and sends mono samples to the InkBoy I²S driver. The scripted route is followed by a 12-second button test with BOOT as A, PWR as B and both as Start. This is a benchmark build without a persistent launcher. The new integration has only been cross-compiled.

## Comparison

```bash
bash scripts/compare-builds "$OLD_ELF" private/board/out/inkgb_rust.elf \
  "$OLD_MAIN" private/main/run.log "$OLD_ALT" private/alternate/run.log private/report
```

The previous ELF and logs are for verification only. The gate compares compiled functions, native routines, addresses, loadable code, replay states and every slice counter. It exits unsuccessfully on the current candidate. See [measured results](BENCHMARK.md). The [historical notes](docs/history/) cover earlier experiments and retired tools.

See [frame deadline analysis](FRAME_DEADLINES.md) for board trace decoding, offline checks and isolated display experiments.
