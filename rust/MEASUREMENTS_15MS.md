# Paired InkBoy measurements at 40 MHz

The measured control is 9381acd with all switches off. The combined build is 85d66af with FAST_PACK, CART_PSRAM, SHARE_ROWS, HOT_IRAM and INTERNAL_HISTORY requested. See [build and trace instructions](FRAME_DEADLINES.md). The same private ROM, symbol map, training data and main replay were used. The combined application reproduced byte for byte on a second build. Both bootloader and application configurations passed the audit. On-chip samples ranged from 39.981 to 39.993 MHz.

| Measured result | Control | Combined |
|---|---:|---:|
| Under 15 ms | 20,294 / 26,366 | 21,037 / 26,366 |
| Under 15 ms share | 76.97% | 79.79% |
| Guest deadline misses | 4,104 | 3,526 |
| Mean frame work | 11.784 ms | 11.325 ms |
| 99th percentile | 25.309 ms | 24.242 ms |
| Worst single-slice frame | 44.483 ms | 44.433 ms |
| Mean synchronous packing | 0.261 ms | 0.234 ms |
| Application size | 2,588,416 bytes | 2,588,976 bytes |

The candidate recovered 763 frames and lost 20 at the strict 15 ms threshold. The worst single-slice frame was 5,748 in the lab. Eleven completed frames span multiple slices. These include stretches of LCD inactivity and are counted in the headline total. The longest combined interval took 152.423 ms. Of the 26,355 single-slice frames, 79.82% met the target.

Moving selected CPU, timer, bus and PPU routines into IRAM increased the linked IRAM text by 7,016 bytes. The 32 KiB cartridge RAM allocation succeeded in PSRAM. The previous packed panel image fell back to PSRAM in the candidate, so both runs used external history. The physical driver and clock settings were unchanged. The generic packing worker divides changed rows by count and can yield the job to the producer. The combined test cannot attribute the speed difference to individual switches.

Even if packing cost were zero with all other timings unchanged, 4,958 combined frames would still miss the target. Across single-slice frames, measured work had a Pearson correlation of 0.80 with distinct guest ROM sites seen by the aligned scalar replay. It was 0.41 with dirty-row count. Combined frames below 15 ms averaged 502 distinct sites. Those at or above 20 ms averaged 1,136. This suggests prioritizing generated code footprint and dispatch on instruction-heavy frames. Cache misses were not directly measured.

## Checks and scope

Both complete recordings passed trace CRC checks. All 26,426 slice durations in guest dots and completion flags matched each other and the host probe. Both offline routes matched the prior 117 simulator checkpoints and the packed images matched the full reference on all 31,985 completed host frames. All 54 Rust tests and four analyzer tests passed. The independent CPU and hardware suites reproduced the frozen results, including the inconclusive original standalone OAM timing-effect diagnostic documented in HARDWARE_TESTS.md.

An earlier candidate capture was interrupted. The paired results use a fresh complete replay with no spliced rows. The first 62 windows in the interrupted and complete candidate recordings each reported 1,868 late scheduler slices. The control reported 2,229. Only one full capture per build was used. Both builds reported the same I²C initialization warning also seen in the older benchmarks. The board counters show display activity. Physical image quality, acoustic output and exact guest state at every instruction were not verified on the board. These measurements cover the scripted route only.
