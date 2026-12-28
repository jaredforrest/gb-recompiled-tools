# Rust compiler and runtime migration

The optimized compatibility build passed the offline replay. The standalone compiler has a large performance gap. A full rewrite remains open.

## Matched workload

| Variant | Total ticks | p99 ticks | Peak ticks | App bytes |
|---|---:|---:|---:|---:|
| C reference | 1,363,657,239 | 226,873 | 282,942 | 3,118,880 |
| Previous Rust | 1,217,181,768 | 220,139 | 278,205 | 2,579,632 |
| Rust ALU, scheduler, bank guards and compiler integration | 1,212,854,236 | 219,783 | 269,109 | 2,674,448 |

Total work fell 0.356%, p99 fell 0.162% and peak fell 3.270% versus the previous Rust build. The app grew 94,816 bytes. Across 26,426 scheduler slices, all 99 recorded checkpoints agreed with the C and previous Rust controls on guest cycles, sample count, PC, state and mono hashes. The state digest covers selected CPU state, RAM, VRAM and framebuffer data. Matching checkpoints cannot prove every intermediate machine state or every route through a game. Individual slices can regress. The gate requires no increase in any of the three aggregate work metrics.

A separate clean regeneration produced identical bank sources and the same SHA-256 for the Xtensa static archive. Two simulator runs also produced identical T and R records. The measurements directory in the private bundle contains compact replay records for the comparison tool. It excludes game data and device logs.

The simulator uses Espressif QEMU, one simulated core, icount shift 2, internal RAM and a checksum sink. These ticks are a simulator work proxy. They do not establish real-time speed at 40 MHz. The physical display, I²S, real button sampling, PSRAM and multicore contention need a paired device run. The board replay loop itself is cross-compiled and its scheduling logic has host tests. The simulator uses a separate test loop.

## Direct compiler

The direct build compiled 837 of 839 instruction sites reachable from the default roots on this input. This is a static count of the discovered graph. Dynamic dispatch, bank changes, interrupt timing and unsupported paths may still return to the interpreter. Five legal base instructions are intentionally left to fallback, including STOP, HALT, DI, EI and LD (a16),SP. Lowering covers 240 base opcode values including the CB prefix, plus all 256 CB subopcodes. A generated fixture type-checks all 496 cases with the runtime. An execution fixture checks cycle placement, a mapper write, bank changes, conditional branches and timing-window exhaustion.

The first 360 slices reached the same first state and sound checkpoint. They cost 174,016,330 ticks versus 10,109,894 for the previous Rust build, about 17.21 times as much work. The direct board app is 487,824 bytes. This short run gives no full-route accuracy or performance guarantee. The large gap is a reason to keep the optimized pipeline as a control while porting its function discovery, fusion, native lowering, call handling and register caching.

## Remaining dependencies and hardware

The compatibility path lowers 514 supplemental locations directly from ROM. It takes only their site addresses from the seed map. It imports the optimized functions and 8,820 aliases through the legacy path. The board build preserves the original display and audio drivers. It includes SDK C bindings and the existing board entry point. Handwritten Rust covers more of the CPU and replay logic, but the remaining translated code still uses raw pointers, duplicated ABI layouts and mutable globals.

Both board targets pass the configuration audit for dual cores, 40 MHz application and bootloader defaults, Wi-Fi and Bluetooth disabled, and power management disabled. The optimized app leaves 471,280 bytes in the 3 MiB slot. A matching ROM needs its own mapped gbrom partition. The existing InkBoy layout lacks it. No device was flashed or repartitioned.
