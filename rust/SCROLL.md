# Horizontal scroll experiment on InkBoy

We selected frames 9,032–9,080 before the benchmark. The control is the top-40 build from 554d28e, recorded as pick.trace. Frames 9,040–9,042 each took over 20 ms in the previous nine captures. In a separate earlier on-device sampling run, six samples on frame 9,041 landed in memmove and three in memcmp. This provided a lead but did not establish their callers or the exact cost of each operation.

## Implementation

Moving the background by one tile retains 20 of the 21 cached tile words. The two slices start one halfword apart. The new code compares all 20 halfwords for equality, with an early exit on any difference. When shifting the source key, it loads four words before each store group, in the direction that preserves unread data. It leaves word 21 outside the moved range. The final tile still comes from the existing source fetch.

When the decoded pixel strip runs out of room, the renderer moves 160 bytes by three tiles. Each 16-byte copy is disjoint because the shift is 24 bytes. The loop direction preserves the rest of the source. Both directions and the unaffected bytes are tested against copy_within. The renderer still checks the current tile data and palette. No changes to guest cycles, input scheduling, display drivers, audio or frame presentation were made.

The Xtensa disassembly shows the three helpers resident in instruction RAM with no outgoing calls. The recompiled cartridge source and native assembly matched the control byte for byte. The application grew from 2,080,688 to 2,081,552 bytes.

## Verification

All 36 runtime tests passed. Normal and split drawing each matched across 9,600 raster snapshots in immediate, deferred and parallel modes. Both host replays compared every framebuffer byte, dirty mask, PCM stream and checkpoint with the previous renderer. All 99 main and 18 alternate simulated Xtensa checkpoints matched both the host and control. Hardware diagnostics and test ROM summaries were unchanged, including nine other-model boot failures and one inconclusive OAM diagnostic. This does not verify arbitrary game states.

For private reproduction follow SELECTIVE.md inside rust/ with the same driver, toolchain, clock and profile settings. Use an existing matching private profile or regenerate it. The renderer is independent of the frequency counts. From rust/ run these focused checks with an absolute ROM path.

```bash
git worktree add --detach private/before 554d28e
cargo test --locked --offline
nu scripts/check-raster.nu
for r in main alternate; do
  AUDIO_WORKER=0 nu scripts/check-raster-route.nu private/before/rust "$ROM" "compiler/tests/data/$r.inc"
done
```

For the recorded comparison, use the repository root and the included captures.

```bash
cargo run --locked -- smoothness benchmarks/geometry/pick.trace benchmarks/geometry/slide.trace
```

For the standalone archive, extract it, open index.html, or regenerate with Git, stable Rust, Bash and Node.js.

```bash
git clone source.bundle tree
bash compare.sh
node check.js
```

The 49-frame target is inclusive. An ordinary frame comprises one execution slice. Two consecutive ordinary frames each strictly above 20,000 microseconds form a pair. A run of three contributes two pairs. All complete intervals count against 15 ms. We include synchronous packing and display submission in work. The completion gap also includes pacing and reporting. Backlog is estimated from processing time and guest dots, without pacing or the 25 ms rebase. See SMOOTHNESS.md for details. Panel settling and speaker output were not independently observed. One scripted recording per build cannot establish repeatability or whole-game performance.

## Trial design and recovery

The first scroll-only export skipped one 16-slice packet starting at slice offset 22,000. It failed the continuity check and is excluded. The repeat used the same firmware binary and passed continuity and CRC checks. That recording showed a new pair on frames 9,073 and 9,074, with both frames spending about 1.2 ms packing the screen.

In the follow-up trial the panel task ran at FreeRTOS priority 19 instead of 20. The raster and packing task remained at 20 and audio at 21. This lets the renderer preempt the panel when both need the second core. Only one machine instruction differed in the application disassembly. The display driver, timing settings, audio, inputs, clock and guest execution remained unchanged. The number of panel updates is a proxy for output activity. It cannot establish that every update appeared on time.

The archive includes priority.patch for the separate scheduling trial. Apply it from the cloned repository root with `git apply ../priority.patch` and regenerate the board build in a fresh directory, using the same private game crate. For comparisons use priority.trace in place of slide.trace. The two dashboards show each trial against pick.trace. The priority trial was chosen after looking at the scroll-only result. Recorded frame times are observations, not a guarantee about other inputs or runs.

## Verified results

| Target frames 9,032–9,080 | Top 40 | Scroll | Scroll and scheduling |
| --- | ---: | ---: | ---: |
| Frames above 20 ms | 9 | 9 | 5 |
| Overlapping pairs above 20 ms | 2 | 1 | 0 |
| Overlapping pairs above 15 ms | 18 | 9 | 7 |
| Peak estimated backlog in ms | 29.673 | 17.315 | 9.028 |
| Worst processing time in ms | 24.797 | 25.113 | 24.547 |
| Mean processing time in ms | 16.805 | 16.441 | 15.653 |
| Completion gap pairs above 20 ms | 4 | 2 | 1 |

Frame 9,041 took 20.911, 14.537 and 14.430 ms respectively. The scheduling change brought frame 9,074 from 20.727 to 18.664 ms. The final trial had only 3 microseconds of margin on frame 9,060. Frames 9,059 and 9,060 still had completion gaps of 25.471 and 20.097 ms. Use the completion gap view to inspect pacing independently of processing time.

| Full route, 26,366 frames | Top 40 | Scroll | Scroll and scheduling |
| --- | ---: | ---: | ---: |
| Ordinary frames above 20 ms | 100 | 95 | 75 |
| Ordinary pairs above 20 ms | 7 | 3 | 2 |
| Frames above 15 ms | 1,414 | 1,359 | 1,234 |
| Missed guest budgets | 604 | 574 | 517 |
| Panel updates | 4,273 | 4,266 | 4,154 |

The sole remaining three-frame streak in the scheduling trial was 5,790–5,792 in Oak’s lab. The 11 multi-slice intervals all exceeded 20 ms. The scheduling trial shifted 17,952 additional raster jobs to the worker compared with the scroll-only run. The panel update counter decreased 2.8% from the control. Keep priority.patch experimental until panel behavior can be evaluated directly. The original firmware was restored after each installation. For the final restoration all 8 MiB matched the backup and the home menu started.
