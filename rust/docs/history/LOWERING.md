# Instruction lowering and register allocation

Use the [function build and reproduction commands](FUNCTIONS.md). The opt-in function compiler takes a matching local DMG cartridge, address map and frequency profile. The default page compiler and the compatibility path are unchanged. The generated fast paths have no game addresses or captured register values built into the compiler. Existing hardware, cartridge and map constraints still apply.

## What changed

* The compiler now distinguishes direct branch targets in different physical banks. A jump from fixed ROM to the switchable window still protects the destination across all banks. Return sites and accelerator exits remain conservative. Unexpected entries inside fused runs fall back.
* On 521 hot, single-exit runs in this build the compiler tracks which byte registers and flags are read before assignment and which are modified. It loads live inputs, keeps intermediate values in locals and commits only dirty registers. LLVM still allocates the physical Xtensa registers. The existing nine assembly loops retain their own allocation.
* The supported operations include register moves, immediate pair loads, byte arithmetic and logic, bit tests and changes, and fixed WRAM and HRAM accesses within the existing guards. Moves alone use the old path. Barriers, unknown effects and unsupported instructions retain ordinary lowering. The event reservation must cover the whole run with time remaining. Pending EI, an insufficient window or a failed memory guard takes the existing scalar path. Cold RET instructions share the runtime's timed helper.
* The device build uses 2,762,848 bytes, leaving 382,880 bytes in the 3 MiB app slot. The previous function build used 26,480 more bytes. The board audit checked 40 MHz for bootloader and app with dynamic scaling, Wi-Fi and Bluetooth disabled. No device was written.

## Measurements

These are deterministic QEMU counter units under the [same harness](FUNCTIONS.md), with one active core, internal RAM and checksum sinks. Lower is better. These numbers cannot establish physical frame deadlines, battery life or live panel throughput.

| Replay metric | Optimized reference | Previous standalone | Current standalone | Current vs reference |
|---|---:|---:|---:|---:|
| Main total | 1,207,416,934 | 1,236,157,791 | 1,222,780,206 | +1.272% |
| Main p99 | 168,863 | 149,547 | 149,588 | −11.415% |
| Main maximum | 242,037 | 254,122 | 262,196 | +8.329% |
| Alternate total | 227,511,816 | 238,733,843 | 236,921,824 | +4.136% |
| Alternate p99 | 212,341 | 222,419 | 223,109 | +5.071% |
| Alternate maximum | 322,621 | 307,253 | 306,846 | −4.890% |

The retained variant improved both totals against the previous standalone build and had the lowest main total in this series. Both p99 values and the main maximum increased against that build. The optimized reference remains the performance target. The largest remaining interval deficits were main checkpoint 28 (+3,730,586) and alternate checkpoint 4 (+1,734,110). The private bundle includes lowering.trace, lowering-alt.trace and the two corresponding interval CSVs. The pinned Xtensa static archive SHA-256 was c841c4685e82ba14b4d531ab97d9c61151e1f7890f8b7632dcf49b66242431b4.

## Reading the function comparison

The original strict functions.csv and executable-section gates are unchanged. The additional lowering.csv from scripts/compare-builds is diagnostic. It pairs common symbols by name and uses disassembly by address so aliases are included. The file lists decoded instruction, call, stack-relative word access and literal load counts, entry frame sizes, and explicit register masks. Stack accesses can include arguments or saved values. Counts are static, include aliases and may include inline data decoded as instructions. They do not measure dynamic execution frequency or spills.

The first_shape_change column compares mnemonics and explicit address-register operands in order, ignoring immediates and addresses. Offsets and register masks are hexadecimal. Of 566 body symbols, 303 first differed by mnemonic and 260 by register operands. Three names share a single RET routine. Only its L32R displacement changed, with the same destination register and resolved helper. The literal diagnostic accepts matching resolved values or exact symbol names, without proving equivalence of the referenced code. Zero body symbols passed strict byte equality. All nine native loops had equal bytes at different addresses. A control build reusing the optimized banks matched all 575 symbols, executable sections and replay counters.

Across the 566 body symbols the compiler emitted 702,760 decoded instructions against 652,348 in the reference, with 25,757 calls against 39,121. Summed frame sizes were 31,872 against 25,648 bytes. Inlining can enlarge the code even when calls decrease. The remaining mismatch spans control flow, helper boundaries, register allocation and layout. A matching instruction count or peak alone cannot pass the strict gate.

## Accuracy checks

Run the compiler tests in FUNCTIONS.md. The register test compiles emitted fragments and compares their registers, flags and touched memory against the existing scalar helpers. Eight ALU operations cover every byte pair and carry input. Another 445 sequences cover 512 inputs each, totaling 1,276,416 comparisons. The integration fixture instruments slow ticks at an exact boundary, an earlier side exit and a pending interrupt enable. It also checks that a different bank's jump does not split the tested run.

All 99 main and 18 alternate recorded checkpoints matched across 32,075 slices. The alternate replay repeated every counter exactly. All nine native paths passed 2,304 interpreter test states, including 1,828 nonempty executions. These samples and the differential tests cannot prove whole-game accuracy.

## Other experiments

Each row used the same reference. These are separate builds with interacting changes. The numbers cannot isolate the cost of one instruction or register assignment. Only the retained implementation is included in the source bundle.

| Variant | Main total gap | Alternate total gap | App bytes |
|---|---:|---:|---:|
| General register promotion | +4.239% | +5.968% | 2,787,152 |
| Promotion with fused terminal branches and shared returns | +3.795% | +2.952% | 2,742,464 |
| Bank-aware targets and selective promotion (retained) | +1.272% | +4.136% | 2,762,848 |
| Single ALU promotion and shared slow steps | +3.335% | +3.257% | 2,630,960 |
| Previous variant with interrupt guard at dispatch | +3.798% | +3.255% | 2,788,432 |
| Dispatch guard and short ALU leaves | +2.562% | +1.998% | 3,056,880 |
| Short leaves with out-of-line arithmetic and timing helpers | +3.399% | +6.805% | 2,505,824 |
