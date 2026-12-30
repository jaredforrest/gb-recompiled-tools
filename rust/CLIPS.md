# Short scanline jobs on the 40 MHz InkBoy

The control is the earlier relay capture. The candidate adds 1,312 bytes to the application (2,267,664 to 2,268,976). Both builds use direct jumps, the same 566 compiled CPU functions, original panel and audio drivers, board inputs, scripted route, panel priority patch and 40 MHz limit. No sampling is enabled in the timed runs.

## What changes

With CLIP_JOBS=1 and RASTER=1 the CPU can queue background or window runs 16 to 47 pixels wide after the PPU has clipped them at sprite and window boundaries. A sprite covers at most eight pixels. The producer snapshots both bitplanes, palette and fine scroll while guest memory is current. The consumer only reads that immutable copy and writes exactly the requested framebuffer bytes. Timing and side effects stay on the CPU. The renderer uses the existing completion barriers. The worker never reads live VRAM.

The 64 snapshots use 1,024 bytes and the additional queue entries use 384 bytes. On exhaustion the old immediate renderer handles the run. The CPU also extracts single pixels directly from the two bitplanes and fills all-zero tile fragments with the current shade for raw color zero. Long spans, sprite overlays and flat palettes keep their existing paths. This experiment is opt-in.

## Reproduction

From the repository root the captured timings can be compared without a ROM.

```bash
g=benchmarks/geometry
cargo run --locked -- smoothness "$g/relay.trace" "$g/fleck.trace"
cargo run --locked -- deadlines "$g/relay.trace" "$g/fleck.trace" --probe "$g/host.probe" > paired.csv
RUSTFLAGS='--cfg raster --cfg clip_jobs' cargo test --locked --manifest-path rust/Cargo.toml
CLIP_JOBS=1 nu rust/scripts/check-raster.nu
```

The device build uses the pre-refactor layout for comparability. From a current checkout use the following to recreate it. Keep the cartridge, generated crates and firmware private.

```bash
git worktree add --detach ../clips-board 500b17d
git -C ../clips-board apply "$PWD/rust/legacy-clips.patch" rust/priority.patch
cd ../clips-board/rust
export RASTER=1 CLIP_JOBS=1 AUDIO_WORKER=0
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export OUTLINE_RESIDENT=jump WRAM_FUSION=1 WRAM_LIMIT=40 FUNCTION_MODE=resident
```

Follow SELECTIVE.md and DUAL.md for training and building, including WRAM_PROFILE. Leave PC_SAMPLE and DUAL_SLICES unset. Generate a new crate with scripts/functions from these sources before using scripts/firmware. Reusing a previous generated crate also reuses its runtime. Set CLIP_JOBS=0 for control. Verify two identical backups against the live flash before installation and verify the entire flash and home menu on restoration.

The modular version on main passed the same host pixel, dirty-mask and PCM comparisons on both routes as the measured layout. Both passed 9,600 raster snapshots in each of two drawing modes. Additional tests cover every width and fine scroll offset, VRAM and palette mutation before consumption, exact store boundaries, and queue exhaustion. These checks compare against the existing implementation and do not establish accuracy for every cartridge or timing on other routes.

In the downloadable archive, run `git clone source.bundle tree` and `bash compare.sh` alongside the extracted files with Cargo and Node installed to regenerate the report.

## Coverage

A separate single-core Xtensa simulator replay counted code paths without relying on simulator elapsed time. All 99 checkpoints matched the reference. The short queue handled 55,257 jobs covering 1,640,416 pixels in ordinary intervals. It ran in 39 of the 42 baseline frames over 20 ms, with 427 jobs and 11,738 pixels in that subset. In frame 5,748 it captured 281 pixels in 10 jobs. The scalar host replay grouped transfers differently, so its coverage would have understated use in compiled execution.

The archive's coverage.csv pairs these counters with uninstrumented device timings. The single_pixels, zero_pixels and cached_pixels fields count pixels handled in the immediate fragment loop. The clips and clip_pixels fields count newly queued jobs and pixels. The all_jobs column includes all queued jobs, including these clips. None of these counts measures CPU stalls or guarantees that a queued job was claimed by the worker. The dirty_rows field comes from the separate host probe.

## Device results

| Metric | relay | fleck |
|---|---:|---:|
| Ordinary frames above 20 ms out of 26,355 | 42 | 37 |
| Of those, all 144 rows dirty on host | 29 | 26 |
| Adjacent ordinary pairs both above 20 ms | 0 | 0 |
| Ordinary frames above 22 ms | 6 | 9 |
| Worst ordinary frame in ms | 26.752 | 26.321 |
| Total ordinary excess above 20 ms in ms | 53.287 | 51.849 |
| Adjacent ordinary pairs both above 15 ms | 47 | 48 |
| All intervals at or below 15 ms out of 26,366 | 25,536 | 25,526 |
| Guest deadline misses | 358 | 359 |
| Mean work in ms | 8.995 | 9.004 |
| 99th percentile work in ms | 17.337 | 17.302 |

Eight ordinary frames crossed down through 20 ms, three crossed up and 34 stayed over. Across frames 9032–9080 in the lab the count fell from five to two. Frame 5748 remained worst. Frame 25337 rose from 21.610 to 23.466 ms. The average across the 8,524 ordinary frames with all rows dirty went from 9.510 to 9.514 ms. There is no evidence of a broad speedup. Keep this candidate available for another paired trial before changing defaults.

All 11 multi-slice intervals exceeded 20 ms in both builds and are included in the all-interval figures. Work excludes pacing and optical response. The board reported 39,986–39,992 kHz. Trace integrity and guest boundaries passed. The original 8 MiB flash was restored and verified and the home menu started. This comparison uses one new recording and one earlier baseline recording. It cannot establish repeatability, individual optimization effects or game-wide performance.
