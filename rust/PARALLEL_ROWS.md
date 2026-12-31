# Parallel DMG scanline preparation

See [queued audio and scanline events](STREAM.md) for the next three hardware experiments.

The [interrupt benchmark](IRQ.md) found that core 1 waited on 80.4% of opening samples and 49.1% of lab samples. Those percentages describe one instrumented replay. They include periods with no independent work ready to run.

Enable the experiment with `PARALLEL_ROWS=1` alongside `RASTER=1`. The existing raster worker already decodes and paints queued rows. This option moves background map lookups, signed or unsigned tile addressing and the 21 bitplane loads for eligible partial transfers into the same jobs. It targets long background spans of at least 48 pixels after clipping at window and sprite edges. The producer still schedules each PPU mode, computes fetch stalls, services interrupts and samples the scroll and palette at the original dot. Short clips, sprite overlays and reusable full lines retain their existing paths.

## Ordering and cost

The producer tracks 32 dirty pages of 256 bytes each in DMG video memory. Before the first deferred fetch it copies changed pages into an aligned 8 KiB mirror. The mirror stays immutable until the consumer finishes. A VRAM write during a batch forces subsequent spans to use their original eager captures until the next join. The consumer never reads live VRAM, changes tile subscriptions or borrows the CPU context. The queue holds 144 extra descriptors and falls back on exhaustion. The producer can reclaim unstarted work at a barrier.

This trades RAM and copying for shorter producer work. A queued span may execute locally. The fraction executed remotely depends on scheduling and display contention. Only matched board recordings can establish an elapsed-time gain.

## Reproduction

From the rust directory use an empty private directory OUT, a private Yellow ROM and the environment from [FLOOR.md](FLOOR.md). The stock reference is the previous interrupt build.

```bash
set -eu
mkdir "$OUT/stock"
git -C .. archive 4f661f0 rust | tar -x --strip-components=1 -C "$OUT/stock"
export PARALLEL_ROWS=1 CLIP_JOBS=1 AUDIO_WORKER=0
RUSTFLAGS='--cfg raster --cfg clip_jobs --cfg parallel_rows' cargo test --offline --locked --lib
nu scripts/check-raster.nu
nu scripts/check-raster-route.nu "$OUT/stock" "$ROM" compiler/tests/data/yellow-jp-v10.inc
for route in main alternate; do
    nu scripts/check-raster-route.nu "$OUT/stock" "$RED" "compiler/tests/data/$route.inc"
done
```

To isolate the change, copy the private trained interrupt crate from [IRQ.md](IRQ.md) into a fresh directory and update its guest modules. Use the same 51-row prefix, probe list, compiler flags and driver settings as before.

```bash
cp -r "$IRQ_GAME" "$OUT/parallel"
cp src/guest/{ppu_pixels,ppu_tracking,raster,raster_draw,raster_fetch,raster_tests}.rs "$OUT/parallel/src/guest/"
export REPLAY_ROWS="$OUT/rows" DUAL_SLICES="$OUT/slices"
export PC_SAMPLE=1 RASTER=1 PLAYOUT=1 GRAY_OVERLAP=0
FLOOR_STAGE=4 nu scripts/firmware.nu "$ROM" "$OUT/parallel" "$OUT/board" board
nu scripts/event-count.nu "$ROM" "$OUT/parallel" "$OUT/rows" "$OUT/events"
```

These commands do not flash the device. Use the [backup and restore procedure](PLAYOUT.md) for authorized hardware testing.

## Host replay measurements

| Full route | Queued fetches | Pixels | Pages copied | Executed remotely in one host run |
|---|---:|---:|---:|---:|
| Yellow | 11,576 | 1,671,393 | 1,454 | 7,725 |
| Red main | 4,546 | 541,556 | 1,725 | 1,033 |
| Red alternate | 2,286 | 235,306 | 140 | 460 |

All three streams matched the reference byte for byte, including pixels, dirty masks, audio samples, partial audio blocks and replay checkpoints. The normal and split-draw raster tests matched 19,200 snapshots across immediate, deferred and threaded execution. In Yellow, route row 2 includes the opening burst and accounts for 8,144 queued fetches. Rows 36–51 in the lab account for 711. Host counts measure coverage and cannot predict ESP32-S3 deadlines.

The instrumented Xtensa replay matched all 51 reference checkpoints and all eight [baseline counter totals](../benchmarks/floor/irq-events.csv) in each of the three measured ranges. The final 40 MHz board image occupies 2,320,640 bytes with 825,088 bytes free in the application partition. The feature remains opt-in after the physical comparison below.

## InkBoy results at 40 MHz

The [parallel capture](../benchmarks/floor/parallel.trace) and [interrupt baseline](../benchmarks/floor/irq.trace) used the same replay and sampling points with audio and panel output active. Clock probes reported 39,990–39,994 kHz. Both capture CRCs passed. All 10,831 guest slice timings and markers matched the host. All 51 checkpoint records matched the earlier hardware run, including state, pixel signatures, sample counts and interpreted and halted guest cycles.

| Metric | Interrupt baseline | Parallel fetch |
|---|---:|---:|
| Strictly under 15 ms out of 10,784 | 7,039 | 6,904 |
| Mean work | 13.988 ms | 14.094 ms |
| Opening mean, frames 353–412 | 31.083 ms | 30.718 ms |
| Lab mean, frames 6,827–10,784 | 15.665 ms | 15.779 ms |
| Worst single-slice frame | 44.845 ms | 44.632 ms |
| Single-slice frames over 20 ms | 858 | 922 |
| Adjacent pairs both over 20 ms, all intervals | 290 | 299 |
| Late slices | 2,873 | 3,198 |
| Peak delay | 991.930 ms | 977.356 ms |
| Dropped audio blocks | 125 | 129 |
| Skipped panel opportunities | 1,236 | 1,217 |

The opening improved on 59 of 60 paired frames. All 60 still exceeded 20 ms. Core 1 wait samples fell from 80.4% to 76.9%. Worker drawing rose from 1.213 to 2.407 ms per opening slice. Core 0 still drew about 20 jobs per slice locally, costing 0.628 ms versus 0.220 ms before. The earlier producer cached tile addresses across rows. The new worker looks up all 21 addresses for every deferred span, including jobs reclaimed by the producer.

The lab offered far fewer eligible spans. Only 1,369 of 3,958 paired lab frames improved. Keep the previous default. A useful follow-up would cache tile addresses within the immutable batch and measure whether earlier delivery of the last jobs reduces local work. These are single runs per build. Scheduling and code placement can also affect small differences.

To compare the recordings from the repository root, run

```bash
cargo run --locked -- playout benchmarks/floor/{irq,parallel}.trace
cargo run --locked -- floor benchmarks/floor/{1,2,3,parallel}.trace
```
