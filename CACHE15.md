# Instruction locality, dispatch and sprite reuse at 40 MHz

This experiment uses the original InkBoy panel and sound drivers, board buttons and scripted inputs. The panel worker still shares packing. Audio conversion stays on the emulation core. The results cover this route on one device. The full comparison uses a saved run of 3393887, the previous best by the inclusive 15 ms cutoff. A separate fresh counter control uses its generated game crate, including the guest runtime, with the instrumented board harness and the first 28 input windows only. Its shorter capture buffer leaves more heap free. It cannot replace the full baseline.

## Changes from 6fbe725

* With resident generation and HOT_IRAM=1, rank functions by observed instruction visits divided by guest instructions plus eight. Exclude costs above 64 and greedily fill a budget of 146. Break ties by the function key. These are selection heuristics. Check the actual link map for each cartridge. The five selected bodies on this build occupy 7,736 bytes of text, excluding padding and literals.
* Resident dispatch uses a sparse two-level table with optional function pointers in each populated 128-byte region. Zero entries still fall back. The bank, halt bug and event guards remain in force. More flash is the cost of removing the final lookup. The ROM, symbols, generated functions and profile stay private.
* The tracked PPU can reuse its sprite index while the same context owns unchanged OAM and sprite height matches. The CPU bus, both DMA paths, both DMG corruption paths, video tracking changes, reset and state load invalidate ownership. After invalidation, a byte comparison can prove equality. Untracked contexts always compare. External code that writes tracked storage directly must call s3_invalidate_lines before resuming. The renderer still reads live tile data.
* ESP32-S3 EXTMEM instruction bus counter deltas bracket each playback window. They include other-core activity, pacing and interrupts. The counts measure accesses and misses. They do not measure stall cycles. Changes in flash alignment, driver scheduling and code footprint confound individual attribution.

## Repeat

Set up the toolchain, 40 MHz SDK patch, original drivers and local inputs as in README.md, FRAME_DEADLINES.md and NATIVE15.md. From a clean checkout with ROM and SYMS set, use fresh private destinations.

```bash
set -eu
umask 077
mkdir private
cargo test --locked --offline
cargo test --locked --offline --manifest-path compiler/Cargo.toml
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1 AUDIO_WORKER=0
export FUNCTION_MODE=resident
bash scripts/standalone "$ROM" "$SYMS" private/game
bash scripts/native-check private/game "$ROM" private/oracle
bash scripts/firmware "$ROM" private/game private/board board
xtensa-esp-elf-nm -nSC private/board/out/*.elf | grep '^403.* T body_'
for route in main alternate; do
  REPLAY_ROWS="compiler/tests/data/$route.inc" bash scripts/run "$ROM" private/game "private/$route"
done
bash scripts/check-replay "$ROM" private
git worktree add --detach private/base 3393887
bash private/base/scripts/standalone "$ROM" "$SYMS" private/base-game
head -28 compiler/tests/data/main.inc >private/prefix.inc
REPLAY_ROWS="$PWD/private/prefix.inc" bash scripts/firmware "$ROM" private/base-game private/control board
```

These commands do not flash hardware. Only perform a separately authorized temporary installation with a verified backup, restore and complete chip verification. Capture each trace through COMPLETE. Use the original full recording as baseline.trace, the short control as control.trace and the new full recording as candidate.trace.

```bash
python3 scripts/cache_windows.py control.trace candidate.trace >cache.csv
python3 scripts/deadlines.py baseline.trace candidate.trace --require-all >paired.csv
```

The second command intentionally returns a failure status for any missed target. The optional host probe adds site and graphics columns. See START.txt in the results archive to reproduce the exact tables.

## Accuracy checks

All 99 main and 18 alternate checkpoints agree with scalar execution and the earlier build for captured state and audio. All 44 native paths passed 11,264 randomized comparisons, including 9,947 nonempty cases. The CPU and timing suite had 79 intended passes. Nine other-model boot checks are outside DMG scope. The hardware suite matched the previous report, including 13 sound, four memory timing and eight OAM passes. Blargg OAM timing_effect still gave no verdict on either this runtime or SameBoy, so the hardware suite remains incomplete. See HARDWARE_TESTS.md for the bounded diagnostic. The physical board checks timing boundaries and trace integrity. Neither the panel image nor acoustic quality was independently measured.

The simulator work gate failed. Total work fell 0.79% on the main route and 3.98% on the alternate. Main p99 rose 43.91% and alternate peak rose 11.40%. These counts are not board microseconds. Keep both sets of results. Both board runs retained the existing I²C initialization warnings.

## Physical outcome

The full capture ran at measured 39.986–39.992 MHz with a configured 40 MHz clock. All 26,426 slices matched guest ticks, completion markers and windows, including the aligned scalar probe. Eleven completed frames span multiple slices, mostly LCD transitions. They remain in the totals. The work measurement includes synchronous packing and submission, and excludes deliberate pacing and physical panel response.

| Metric | Previous best | Candidate |
| --- | ---: | ---: |
| App bytes | 2,030,624 | 2,169,776 |
| At most 15 ms | 23,612 | 23,495 |
| Over 15 ms | 2,754 | 2,871 |
| Guest deadlines missed | 1,256 | 1,272 |
| Mean ms | 10.145 | 10.089 |
| p99 ms | 20.821 | 20.501 |
| Worst single slice ms | 34.783 | 33.250 |
| Longest completed interval ms | 156.444 | 155.724 |
| At least 20 ms | 375 | 341 |
| Total excess seconds | 6.918 | 6.825 |

The fresh 28-window comparison had 8,635,031 versus 8,417,054 misses, down 2.52%. The miss rate fell from 0.9816% to 0.9555%. Frames exceeding 15 ms fell from 646 to 600 of 7,108. The comparison covers the start of the lab. Only the archived full baseline has timings for the rest of the route. It has no cache counters.

The full candidate recovered 214 frames and lost 331. Against the previous best, 59 more lab frames met the target, 15 fewer in the first wild battle, three more in the second, 74 fewer in the second Route 1 stretch and 87 fewer on the walk to Viridian. The candidate also lost 63 frames overall against the 44-region local-audio variant. Treat these single runs as directional. Keep 3393887 as the speed reference. The candidate stays on perf/cache15.

Peak single-slice work was frame 5,748 in the lab. Only 0.731 ms of its 33.250 ms was measured packing. Subtracting all measured packing still leaves 2,555 frames above 15 ms. This arithmetic cannot model concurrent contention. The next useful experiment is to compare the sprite change alone on the old dispatch layout, then toggle placement and direct dispatch independently across the full route. The dense group with 96 or more dirty rows accounts for 129 net losses, while other frames gained 12. A lab-only benchmark would have selected the wrong winner.

Both temporary installations ended with a full 8 MiB chip digest match against the verified original backup and a confirmed boot to the original home menu.
