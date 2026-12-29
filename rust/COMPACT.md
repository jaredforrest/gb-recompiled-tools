# Compact CPU code at 40 MHz

The target here includes exactly 15,000 µs. The [previous experiment](MEASUREMENTS_15MS.md) used a strict cutoff. Recounting its measurements gives 21,039 passes instead of 21,037. Both results refer to the same recording.

## What changed

The static recompiler can put scalar loads, stores, ticks, jumps, calls and returns behind shared instruction-RAM routines. The fast WRAM, event and stack checks stay in those routines. Group reservations, native loop discovery, interrupt boundaries and per-opcode timing remain in force. This mode selects no game-specific addresses or input windows.

Both builds use the same cartridge, symbols, controller rows and board flags. The earlier optimized image is from the perf/under15 branch. The new build uses FUNCTION_MODE=compact. See [build and analysis commands](FRAME_DEADLINES.md).

All 566 body symbols total 1,326,136 bytes, down from 1,729,970 bytes, using the sum of linked symbol sizes. The first version of the optimization grew beyond the 3 MiB partition because helpers were inlined. It never ran on the device. Explicitly keeping shared copies out of line brought the image back within the existing partition.

## Validation and interpretation

Both QEMU replays matched the scalar reference and earlier simulator state and mono audio digests at all 117 checkpoints. The assembly for all 21 selected native regions remained identical. QEMU total work rose 1.78% on the main sequence and 3.07% on the alternate. QEMU does not measure real instruction fetch stalls. Only the main sequence was measured on the board.

The first compact run completed its scripted input, but the host lost trace data. Its incomplete trace was rejected. The follow-up build added a delay after every two packets only while exporting data after scripted and live playback. The 566 linked body addresses moved eight bytes earlier with no size changes. The retry uses its own complete recording. The comparisons do not splice data from different runs.

The hardware comparison measures work on the emulation core, including synchronous packing. It excludes intentional pacing and does not measure optical display latency. The strictest interpretation counts all completed frames including intervals spanning multiple scheduler slices. Such intervals can include periods with the LCD disabled. The single-slice breakdown is additional context. A guest deadline follows the actual dot count and is distinct from the 15 ms requirement.

## Physical results

The verified trace contains 26,426 slices across 99 windows. The measured core clock samples were 39.989, 39.986 and 39.993 MHz. The board reported cartridge storage in PSRAM and external panel history. The existing I²C initialization warnings appeared twice during startup. These runs do not establish that every input or peripheral works.

| Metric | Previous | Compact |
| --- | ---: | ---: |
| App bytes | 2,588,976 | 2,183,056 |
| Frames at or below 15 ms | 21,039 / 26,366 | 22,907 / 26,366 |
| Frames above 15 ms | 5,327 | 3,459 |
| Guest deadline misses | 3,526 | 1,582 |
| Mean ms | 11.325 | 10.395 |
| 99th percentile ms | 24.242 | 21.434 |
| Single-slice maximum ms | 44.433 | 36.696 |
| Overall maximum ms | 152.423 | 156.901 |
| Total excess above 15 ms in seconds | 17.609 | 8.603 |

The change recovered 1,875 frames and lost seven. All 11 multi-slice intervals exceeded 15 ms. The longest was opening frame 2 across 13 slices. The worst single-slice case was frame 5,748 in Oak’s lab, with 1.160 ms spent packing and 35.536 ms of other work. Subtracting all recorded packing time still leaves 3,105 failures. This is a diagnostic calculation, not a measurement of parallel execution.

Of the misses, 3,171 had at least 96 dirty rows. These frames warrant separate timing of scanline generation, guest execution and memory stalls. The correlation alone cannot assign the cost to the PPU. The all-frames gate fails. These measurements cover one route and one complete trace per build. They cannot bound the worst case for the whole cartridge.
