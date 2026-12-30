# Parallel DMG scanline preparation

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
bash scripts/check-raster
bash scripts/check-raster-route "$OUT/stock" "$ROM" compiler/tests/data/yellow-jp-v10.inc
for route in main alternate; do
    bash scripts/check-raster-route "$OUT/stock" "$RED" "compiler/tests/data/$route.inc"
done
```

To isolate the change, copy the private trained interrupt crate from [IRQ.md](IRQ.md) into a fresh directory and update its guest modules. Use the same 51-row prefix, probe list, compiler flags and driver settings as before.

```bash
cp -r "$IRQ_GAME" "$OUT/parallel"
cp src/guest/{ppu_pixels,ppu_tracking,raster,raster_draw,raster_fetch,raster_tests}.rs "$OUT/parallel/src/guest/"
export REPLAY_ROWS="$OUT/rows" DUAL_SLICES="$OUT/slices"
export PC_SAMPLE=1 RASTER=1 PLAYOUT=1 GRAY_OVERLAP=0
FLOOR_STAGE=4 bash scripts/firmware "$ROM" "$OUT/parallel" "$OUT/board" board
bash scripts/event-count "$ROM" "$OUT/parallel" "$OUT/rows" "$OUT/events"
```

These commands do not flash the device. Use the [backup and restore procedure](PLAYOUT.md) for authorized hardware testing.

## Host replay measurements

| Full route | Queued fetches | Pixels | Pages copied | Executed remotely in one host run |
|---|---:|---:|---:|---:|
| Yellow | 11,576 | 1,671,393 | 1,454 | 7,725 |
| Red main | 4,546 | 541,556 | 1,725 | 1,033 |
| Red alternate | 2,286 | 235,306 | 140 | 460 |

All three streams matched the reference byte for byte, including pixels, dirty masks, audio samples, partial audio blocks and replay checkpoints. The normal and split-draw raster tests matched 19,200 snapshots across immediate, deferred and threaded execution. In Yellow, route row 2 includes the opening burst and accounts for 8,144 queued fetches. Rows 36–51 in the lab account for 711. Host counts measure coverage and cannot predict ESP32-S3 deadlines.

The instrumented Xtensa replay matched all 51 reference checkpoints and all eight [baseline counter totals](../benchmarks/floor/irq-events.csv) in each of the three measured ranges. The final 40 MHz board image occupies 2,320,640 bytes with 825,088 bytes free in the application partition. The feature is opt-in pending physical measurements.
