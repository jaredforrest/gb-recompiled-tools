# Standalone build measurements

The private cartridge tested here used 565 ROM entries plus one mutable HRAM stub. The compiler emitted 566 bodies covering 21,435 ROM sites and 25 native Xtensa loops. Two independent runs of scripts/verify-standalone's generation procedure gave identical crates, including host counts, decoded function map, Rust source and assembly. No generated bank tree was supplied. The entry symbols came from a one-time reduction of the previous function index.

## Accuracy and work

Both candidates use the same guest input sequences. The baseline is the previous optimized build. The new build includes the Rust simulator harness. The alternate sequence was withheld from training. Lower counters mean less simulated work.

| QEMU measure | Main baseline | Main Rust | Change | Alternate baseline | Alternate Rust | Change |
|---|---:|---:|---:|---:|---:|---:|
| Total | 1,207,416,934 | 1,201,736,713 | −0.470% | 227,511,816 | 225,134,069 | −1.045% |
| p99 | 168,863 | 148,464 | −12.080% | 212,341 | 208,929 | −1.607% |
| Peak | 242,037 | 253,132 | +4.584% | 322,621 | 249,115 | −22.784% |

All 99 main and 18 alternate checkpoints matched across 26,426 and 5,649 slices respectively. The comparisons cover guest cycle totals and sample counts per interval, PC, a cumulative hash of CPU state, memory and framebuffer, and a rolling hash of submitted mono samples. They do not prove all intermediate states or all paths in the game. The native oracle checked 25 paths with 6,400 starting states, including 5,695 nonempty executions. Its comparison covers guest ticks, PC, registers, flags, WRAM and HRAM.

**Exact parity fails.** All 566 reference body names are present. Each linked body differs in bytes. Their combined code grew from 1,779,794 to 2,037,324 bytes. Four native entry names overlap with the original nine. Five are absent and 21 are new. The automatic region planner chooses different boundaries. The generated program also differs in function ownership, register allocation and linked addresses. Neither replay has identical per-slice counts.

Three main slices crossed the reference peak of 242,037. They occurred in intervals 28, 45 and 60.

| Slice | Candidate work | Interval work change |
|---:|---:|---:|
| 5,830 | 253,132 | +3,041,981 |
| 9,886 | 246,535 | +3,465 |
| 16,519 | 251,274 | +1,141,857 |

These comparisons use discrete QEMU CCOUNT deltas around play_slice. The Rust harness has different code layout and sample hashing overhead. With the old harness retained solely for an independent diagnostic comparison, the same standalone compiler output changed main work by +0.264% and alternate work by −1.127%. The small aggregate changes cannot establish a physical speedup.

## Hardware build

The dual-core app occupies 2,899,792 bytes of 3,145,728 available. Two builds produced the same SHA-256 digest. The bootloader and app configuration checks both reported 40 MHz. Wi-Fi, Bluetooth, dynamic power management and unicore mode were disabled. The SPI flash clock was configured at 40 MHz. No physical device was flashed or measured. Runtime checks are present for the mapped cartridge and clock on both cores. The panel, button polling, audio driver, task scheduling and flash stalls require device testing before drawing real-time conclusions.
