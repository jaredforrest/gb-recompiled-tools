# Word-sized dispatch on the 40 MHz InkBoy

The comparison keeps the CPU runtime, raster queue, panel driver, audio, input schedule and 40 MHz settings from 500b17d. The reference capture is relay.trace. The candidate recording is wordpc.trace. Each is a full, uninstrumented device replay with the same guest boundaries. These runs do not establish repeatability, optical response or timing elsewhere in the game.

## Compiler change

The optional word-dispatch feature keeps the local instruction selector in a 32-bit Xtensa word in profiled resident functions of at least 32 guest instructions. The architectural PC remains 16 bits. Indirect continuations zero-extend the context PC. Direct continuations use destinations already resolved to 16 bits. This removes repeated truncation and associated literal loads in some dispatch loops.

The same option promotes eligible runs containing direct HRAM or WRAM accesses even when they write no flags. Runs with multiple accesses to the same region bind its base pointer once. They retain byte access order, bank and timing guards, hardware-event exits, and scalar handling of IO. The pointer is local to a reserved run and cannot span a call or bank change.

In the test cartridge the compiler bound 40 HRAM and 51 WRAM bases. Across 566 linked body symbols their total text size changed from 995,445 to 993,583 bytes. Literal-load instructions fell from 65,835 to 65,695, and logical ANDs from 11,938 to 11,770. These are static disassembly counts. They do not measure executed instructions or cache stalls. One alternative normalized every local selector relative to its function entry. Its firmware grew to 2,411,712 bytes and it was not installed. The selected build is 2,266,000 bytes against 2,267,664 for the reference.

## Reproduce

From the repository root, use the following commands for the timing comparison without a cartridge.

```bash
g=benchmarks/geometry
cargo run --locked -- smoothness "$g/relay.trace" "$g/wordpc.trace"
cargo run --locked -- smoothness --timeline "$g/relay.trace" "$g/wordpc.trace" > timeline.csv
cargo run --locked -- deadlines "$g/relay.trace" "$g/wordpc.trace" --probe "$g/host.probe" > paired.csv
cargo test --locked --manifest-path rust/compiler/Cargo.toml --features word-dispatch
```

For a new private build on main follow DUAL.md, DENSE_RUNS.md and SELECTIVE.md, replacing only the final generation command in rust/ with the following.

```bash
OUTLINE_RESIDENT=word WRAM_LIMIT=40 nu scripts/functions.nu "$ROM" private/training private/game
```

Use separate empty directories for control and candidate. Leave PC_SAMPLE and DUAL_SLICES unset. For the exact source layout used in this experiment run these commands from a current clone before following the private build steps. The priority patch is already applied by this sequence.

```bash
git worktree add --detach ../word-board 500b17d
git -C ../word-board apply "$PWD/rust/legacy-compiler.patch" rust/priority.patch
cd ../word-board/rust
```

The board comparison uses that layout because main independently split the runtime, toolchain and firmware into modules. The main compiler emits identical native assembly and matching Rust function bodies after whitespace normalization. Its runtime and firmware layout differ. Keep the measured timings associated with the tested build. Verify two matching flash reads and check the live chip before temporary tests. Verify full restoration and home menu startup afterward.

For the downloadable archive, extract it, run `git clone source.bundle tree` alongside compare.sh and run `bash compare.sh` with Cargo and Node installed. The tables and interactive report regenerate using the two sanitized recordings.

## Accuracy checks

The measured compiler variant passed 461 synthetic register-lowering cases, including store and reload sequences in both RAM regions. Both the measured source layout and the modular version passed the two Xtensa replays against the scalar reference (99 and 18 checkpoints). The modular 40 MHz board build cross-compiled to 2,276,880 bytes. Its timing on physical hardware remains unmeasured. The host comparisons also matched pixels, dirty masks and PCM on both routes. These comparisons detect divergence from the reference, which can itself contain bugs.

## Device result

Keep relay as the baseline. The candidate recovered two ordinary frames and introduced three above 20 ms. Forty remained over budget in both runs. Frame 5748 was the worst in both, with all 144 rows changed. The 27 fully changed frames exceeding 20 ms in the candidate accounted for 40.281 ms of its 58.309 ms total excess. The first priority remains dense rendering alongside compiled execution.

| Metric | relay | wordpc |
| --- | ---: | ---: |
| Ordinary frames over 20 ms out of 26,355 | 42 | 43 |
| Adjacent ordinary pairs both over 20 ms | 0 | 0 |
| Worst ordinary frame (ms) | 26.752 | 26.828 |
| Total ordinary excess above 20 ms (ms) | 53.287 | 58.309 |
| Adjacent ordinary pairs both over 15 ms | 47 | 47 |
| All intervals at or below 15 ms out of 26,366 | 25,536 | 25,525 |
| Guest deadline misses | 358 | 370 |
| Mean work (ms) | 8.995 | 9.005 |
| Instruction cache misses | 30,752,095 | 31,199,371 |

All 11 multi-slice intervals exceeded 20 ms on both builds and are included in the all-interval figures. The times measure work, not physical panel response. The new run reported 39,982 to 39,993 kHz, passed trace integrity checks and matched guest boundaries. The original 8 MiB flash was restored and verified and the home menu booted. One run per build cannot distinguish a small regression from run variability. The changes were measured together, so the counters cannot attribute the difference to any one compiler pass.
