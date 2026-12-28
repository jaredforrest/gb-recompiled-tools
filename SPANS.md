# InkBoy deadline investigation

The baseline is c8a8f11 (perf/raster), with the existing uninstrumented 40 MHz capture. A separate physical profiling build (perf/rasterprobe) measures the baseline, including the replay core's program counter at 1 kHz. The physical candidate (perf/spans) has profiling disabled. All three use the same generated guest Rust and native functions. Each timing build has one capture, so small differences may reflect run-to-run jitter.

## What changed

The original renderer synchronizes both cores before a partial background draw of 48 pixels or longer uses the shared strip cache. This can force pending rows back onto the replay core. When the line cache key is dead, the candidate saves the 21 tile words, effective scroll and palette in it at the original execution time. The existing raster worker can now paint just that interval. It does not read future VRAM values. A second long span on the same line or a live key uses the synchronous path. The line remains unavailable for cache reuse, with zero saved dots. Sprite edges clip the run and an overlapping sprite can cover at most eight pixels. Flat palettes are handled before scheduling. The worker receives its first offer after 16 eligible entries, then every 32 entries, before line 134. No timing edges, sound generation or presentation are skipped. The totals in spans.txt count entries including partial runs and the live-input period, so they are not a frame count.

## Diagnostics

Each profile packet contains the PCs for one slice followed by seven 32-bit words covered by the same CRC. They encode remote and local job counts in the low and high halfwords, the number of pixels entering the partial DMG renderer, cancellation and wait cycles, local draw cycles, worker draw cycles, shared instruction-bus misses and accesses. Worker time overlaps the replay core. Neither elapsed cycle measurements nor shared bus counters isolate cache stall time. Samples can alias and inlined memory operations count against the containing symbol. The wait timer includes cancellation checks on outstanding offers. A slice with no outstanding offer at the barrier records zero wait. Local draw measures queued work completed by the producer, excluding direct partial transfers and line preparation.

The dashboard attributes PC samples by the prior uninstrumented cost. Use the frame filter to select the original 1,774 misses or either rendering density. A 15 ms deadline allows 600,000 cycles per core at 40 MHz. The dashboard includes all multi-slice LCD transitions. limits.txt also examines ordinary single-slice frames separately. Its hypothetical savings combine the uninstrumented baseline with profiling costs, keeping all other work fixed. They are estimates only.

## Reproduce the measurements

Extract the archive and run these commands with Python 3.11+, Git and Node.js. The final command returns nonzero if even one completed interval exceeds 15 ms.

```bash
git clone -b perf/spans source.bundle src
git -C src worktree add --detach ../probe origin/perf/rasterprobe
python3 probe/scripts/raster_profile.py raster.trace profile.trace profile.nm >profile.csv 2>profile.txt
python3 probe/scripts/pc_samples.py raster.trace profile.trace profile.nm >samples.csv
python3 analyze.py
python3 limits.py
node check.js
python3 src/scripts/deadlines.py raster.trace spans.trace --probe host.probe --require-all >strict.csv
```

From src, follow RASTER.md for the local toolchain and drivers. Replace its control revision with c8a8f11. Use RASTER=1 for all firmware. For the profiling build use the probe checkout's scripts/functions to regenerate the crate with the same private training data and set PC_SAMPLE=1 only for its board build. Use xtensa-esp-elf-nm -nSC on the resulting ELF to obtain profile.nm. Verify backups before any temporary installation. Keep game inputs and flash images private.

The two-thread host check compares 9,600 ordinary and 9,600 mid-line snapshots including scroll and palette changes. Both full host routes compare every framebuffer byte and dirty mask, plus checkpoint state, against the prior revision. Xtensa simulation checks 99 main and 18 alternate checkpoints with local completion. Simulated work fell 2.24% on main but rose 1.19% on alternate. The hardware suite remained unchanged including the known inconclusive OAM timing_effect test and nine boot tests for other models. The on-device timing checks validate guest boundaries, not every physical pixel.

## Baseline findings

The full profile contains 244,958 samples. The initial host collector ended the first export early when new packet names fell outside its recognized set. That recording was rejected. The repeated capture verified both CRCs. The supplied profile.nm includes the ESP32-S3 revision 0 ROM symbols from Espressif's 20241011 ROM ELF package as well as app symbols. opcodes.csv groups sampled instruction addresses by mnemonic from xtensa-esp-elf-objdump -d of the profiling app. The 12,003 compiled-body samples on the 1,774 baseline misses include 2,697 literal loads (l32r) and 707 indirect jumps (jx). Samples do not directly measure instruction costs or prove that an access stalled.

On the 1,763 late ordinary frames, 1,331 had no worker contribution. Of those, 1,245 did not generate 32 jobs and 139 did not generate any. Core 0 averaged 0.143 ms in the handoff barrier and 0.584 ms on drawing queued work locally. Even subtracting both measured times and all synchronous packing from the corresponding uninstrumented intervals would recover only an estimated 609 frames. That model excludes other PPU work and assumes no changes to scheduling or cache behavior.

Across these late frames there were 29,434 replay-core samples. Compiled execution and CPU helpers contributed 48.9%, PPU 20.6%, audio 11.7%, memory and bulk helpers 9.0%, synchronization 4.9%, presentation 2.4% and other work 2.4% after rounding. The average shared instruction-bus miss count was 2,434 against 1,200 for passing frames. More execution can itself cause more misses. To isolate the impact, compare native code placement and dispatch changes on equivalent guest workloads.

In the lab, frame 5,748 used 30.516 ms on the baseline. The profile shows 61 queued draws performed locally, zero worker draws and zero barrier wait. The local draws took 1.896 ms. This is too little to explain a 15.516 ms overrun. The remaining work includes preparing lines, applying guest-visible events, executing CPU instructions, memory access, audio and display submission.

## Timing results

The 40 MHz configuration measured 39.992–39.993 MHz on the new physical trial. The previous accepted control trace uses identical input windows. The panel, sound and controls stayed active, including synchronous screen packing and submission. Intentional pacing and optical response are excluded. The initial profiling attempt and its complete rerun are separate from this speed comparison.

| Metric | Whole rows | Earlier offers and spans |
| --- | ---: | ---: |
| At or below 15 ms | 24,592 | 24,727 |
| Over 15 ms | 1,774 | 1,639 |
| Guest duration exceeded | 764 | 691 |
| Mean ms | 9.651 | 9.612 |
| p99 ms | 19.244 | 19.051 |
| Single-slice peak ms | 30.516 | 31.171 |
| Longest multi-slice ms | 144.987 | 144.874 |
| Total excess seconds | 4.102 | 3.758 |
| Application bytes | 2,065,920 | 2,066,160 |

Of 241 recoveries, 214 had at least 96 dirty rows. Another 106 frames became late. The lab had 465 misses, down from 482. Frame 5,748 regressed by 655 µs. The walk to Viridian improved from 225 to 198 misses. Of 1,639 misses, 1,628 were ordinary frames and 11 were multi-slice intervals. Five ordinary frames exceeded 25 ms. The largest interval took 144.874 ms across 13 slices in the opening. These transitions still count even though several span more than one guest frame of time. The strict target failed.
