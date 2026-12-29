# Slow frames and recovery at 40 MHz

Start with the number of ordinary frames above 20 ms, pairs of consecutive ordinary frames above 20 ms and the largest backlog. Compare pairs above 15 ms, true guest overruns, completion gaps and the full 15 ms goal alongside them. Report tradeoffs individually. Use the existing accuracy checks and both replay routes before drawing conclusions about a firmware change.

From the repository root run the following in Bash with stable Rust. Inputs must be clock-checked, CRC-checked device captures with identical guest boundaries. The tool rejects mismatched routes.

```bash
cargo test --locked smoothness
logs=(benchmarks/geometry/{spans,mc,mix,cm,solo,geom,pulse,hot,pick}.trace)
cargo run --locked -- smoothness "${logs[@]}" >summary.csv
cargo run --locked -- smoothness --timeline "${logs[@]}" >timeline.csv
```

The 15 ms goal includes all complete frames. Ordinary frames have one execution slice. Multi-slice intervals, often LCD transitions, are reported separately for the severe count and break adjacency. Count overlapping pairs, including across script rows. Exactly 20 ms is within the severe limit. The pairs_late field checks each member against its own guest duration. The longest15 field is a run length in ordinary frames.

Backlog is a model of unfinished work. For every execution slice, add measured work, subtract guest dots divided by 4,194,304 Hz and clamp at zero. Earlier idle time gives no credit. Use integer arithmetic before converting to microseconds. Peak backlog includes intermediate slices. Timeline backlog is measured at the end of each frame. Carried frames start and finish with positive backlog. This estimate deliberately excludes pacing delays, periodic yields, reporting and the firmware's 25 ms rebase. Completion gaps capture the time between consecutive frame completions including those effects. The first sample has no previous completion and is omitted from gap counts. Neither metric measures optical panel response.

## Existing captures

The selective build (pick) had 100 ordinary frames over 20 ms, seven overlapping severe pairs and a 29.67 ms peak backlog. The default (pulse) had 113, three and 31.47 ms respectively. Each also had eleven multi-slice intervals over 20 ms. A single capture per configuration cannot establish repeatability. These traces cover the scripted route only.

Prioritize frames 9032–9080, especially 9040–9042. All nine recordings exceeded 20 ms on each of those three frames. Check 8980–8981 and 25862–25864 as well. The top-40 configuration improves the overall count and peak backlog but introduces additional consecutive severe frames. Keep the default available for comparisons.
