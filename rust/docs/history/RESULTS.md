# Historical ESP32-S3 Rust baseline

These results predate the standalone Rust compiler. See [MIGRATION.md](MIGRATION.md) for the current build.

**Offline gate passed.** The gate compares total, 99th percentile and maximum simulator work, with no tolerance for a regression. Each candidate must also finish all 26,426 scripted slices and match all 99 C reference checkpoints. A slice is one request to run up to 70,224 guest cycles. It may end early and is distinct from a physical display update.

| Build | Total ticks | p99 | Peak | Application bytes |
|---|---:|---:|---:|---:|
| C reference | 1,363,657,239 | 226,873 | 282,942 | 3,118,880 |
| Previous Rust runtime and generated game | 1,643,475,513 | 235,557 | 293,737 | 3,015,376 |
| Updated Rust runtime, C game | 1,203,967,742 | 147,975 | 275,054 | 3,129,072 |
| Updated Rust runtime and Rust game, size profile | 1,239,077,694 | 219,877 | 281,956 | 2,507,664 |
| **Updated Rust runtime and Rust game, level 2** | **1,217,181,768** | **220,139** | **278,205** | **2,579,632** |

I selected level 2 for generated banks and level 3 for the runtime. Compared with C, total work dropped 10.741%, p99 dropped 2.968%, and peak work dropped 1.674%. The size profile saves 71,968 bytes but has a smaller peak margin. To repeat that variant, set the generated Cargo.toml entry under [profile.release.package.gbbanks] to opt-level = "s" before compiling. Other experimental builds failed the peak gate, including the level 2 run before branch renumbering at 290,178 ticks.

The simulator is Espressif ESP32-S3 QEMU with icount shift 2, one emulation core, internal RAM and a mono checksum sink. Ticks are work proxies. Individual spikes can move between slices. The private archive includes slices.csv in replay order. The selected build cost more on 10,733 individual slices and 12 of 45 non-overlapping 600-slice groups including the final short group. The aggregate pass does not imply per-slice dominance or a guarantee for the entire game.

## What changed

* The Rust PPU processes uninterrupted DMG window lines together when the OAM index is current, STAT sources are disabled, and no trace or startup is active. It stops before WY and the last observable line. Cached rows still require matching registers, window progression, sprite state and VRAM validity.
* Cached sprite rows compare the selected OAM and tile bytes directly before building a replacement line key. The display continues to use the InkBoy scan driver.
* The generated game uses a separate Rust crate. Each generated function uses compact 32-bit state identifiers in place of arbitrary 64-bit labels. Guest addresses and immediates remain unchanged.
* A differential test covers 120 combinations of window position, scroll, LCD control and sprite height over five passes and eight observation points each. All 4,800 observations agreed with single-line advancement on framebuffer, I/O and tested timing fields. Every changed row was marked dirty. Conservative extra dirty marks occur in the previous renderer too.

## Limits

Each replay checkpoint checks guest cycles, sample count, PC, cumulative register, memory and framebuffer digest, and mono digest. This establishes agreement with the C reference on the tested route. The no_std runtime still uses unsafe FFI, and generated game functions retain native Xtensa assembly. This is a private incremental port.

The hardware configuration audit passed for both bootloader and application at 40 MHz with dual cores, radios off and dynamic frequency scaling disabled. The Rust game requires a separate 1,048,576-byte ROM partition. The existing InkBoy layout has none. No device installation or partition change occurred. The last physical C result was 98.356% of frames on time with 433 late out of 26,339. Rust on-device speed, stack and RAM margins, and actual panel and audio timing remain unmeasured.
