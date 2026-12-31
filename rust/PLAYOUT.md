# Timestamped InkBoy playback at 40 MHz

See [the Yellow replay](YELLOW.md) for an example using only a cartridge and scripted inputs.

This opt-in board target implements the conservative [scheduling experiment](../SCHEDULE.md). The default build still uses the original mailbox. This is a benchmark firmware with the normal scripted route followed by twelve seconds of live board input. It does not install a launcher or replace the stock firmware permanently.

## Build and test

Use the toolchain and private training inputs from DUAL.md, SELECTIVE.md and CLIPS.md. Use the current modular checkout, without the legacy layout or priority patches. Use separate empty directories for generated crates and IDF builds. From rust/ run the following in Bash.

```bash
cargo test --locked --test playout
export RASTER=1 CLIP_JOBS=1 AUDIO_WORKER=0 PLAYOUT=1
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export OUTLINE_RESIDENT=jump WRAM_FUSION=1 WRAM_LIMIT=40 FUNCTION_MODE=resident
nu scripts/check-raster.nu
nu scripts/functions.nu "$ROM" private/training private/game
nu scripts/firmware.nu "$ROM" private/game private/board board
for r in main alternate; do
  REPLAY_ROWS="compiler/tests/data/$r.inc" nu scripts/run.nu "$ROM" private/game "private/$r"
done
nu scripts/check-replay.nu "$ROM" private
```

Set WRAM_PROFILE to the matching private site counts, INK_DRIVERS to the InkBoy driver checkout and ESP_RUST to the Xtensa Rust bin directory. The firmware script applies the panel priority adjustment in the build directory. Keep the driver's panel scan cadence, speaker output and radio configuration unchanged. Only install with permission, two identical verified flash images and a live full-chip comparison. Restore and verify the complete image and check the home menu after temporary tests.

## How to read the counters

* Guest time accumulates at 4,194,304 dots per second. The scripted and live loops share one epoch. The 18 ms delay is added to output deadlines. Inputs are sampled before each slice. The producer still executes every guest slice. No early rebasing hides late work.
* Three packed image slots retain separate dirty masks. The panel task selects the latest due image at 33,334 µs intervals and copies changes into its stable history before releasing the queue. Multiple images for the same target share a slot. If full, the producer reclaims the oldest unclaimed slot and increments full. The consumer holds exclusive access while copying a selected image. The revised configuration runs grayscale completion on core 0 and split planning on core 1. No slot can be read and written concurrently.
* PLAYOUT reports peak signed schedule lag clamped at zero and the count above 18 ms in the scripted route. TARGET counts late publications of the newest image due in each nominal panel slot. SLOTS counts serviced and skipped deadlines, including live input and drain time. A repeated or unchanged picture need not indicate a missed deadline. Peak wake delay measures software wakeup, not optical completion. Sum of rounded-down poll ages in milliseconds divided by selections is a lower bound on average input sample age at selection.
* Audio is staged only during startup. The release threshold is 44 ms, allowing one scheduler tick of margin for the 45 ms target. The original driver consumes 512-sample blocks at 31,250 Hz. SOUND compares submission times with the nominal playback clock. The optional DRIVER counters require the instrumented InkBoy audio component and report blocks submitted, written and dropped. A successful write does not guarantee uninterrupted sound at the speaker.
* The Xtensa simulator checks the generated guest and emulated hardware. Board-only buffering is exercised separately in host tests and on the physical board. The main trace covers only the scripted route. The panel and sound totals include the subsequent live segment.

## Physical results

The original five-image FIFO is commit d8ef2e8 (paced). Its history buffer fell back to PSRAM. The revised build (paired) combines pending images for the same panel deadline, stores three images, uses internal panel history and moves grayscale completion to core 0. Both used 18 ms video delay, a 45 ms audio target and 40 MHz. The application sizes were 2,284,208 and 2,284,528 bytes. The physical device matched the full 8 MiB backup before both installations and after each restoration. The original home menu started after both tests.

| Metric | First | Revised |
|---|---:|---:|
| Scripted slices above the delayed deadline out of 26,426 | 0 | 0 |
| Peak lag relative to the guest clock (ms) | 17.241 | 16.673 |
| Ordinary frames doing over 20 ms of work | 63 | 46 |
| Adjacent ordinary pairs above 20 ms | 0 | 0 |
| All intervals within 15 ms of raw work out of 26,366 | 25,141 | 25,337 |
| Audio blocks written / submitted | 27,730 / 27,730 | 27,730 / 27,730 |
| Submissions after their target time | 0 | 0 |
| Panel task slots serviced | 11,529 | 11,602 |
| Panel task slots skipped | 2,103 | 2,030 |
| Longest panel task wake delay (ms) | 378.779 | 377.277 |
| Full queue events | 2,059 | 868 |
| Latest published images late for their first nominal slot | 0 | 0 |

The revised build combined 13,475 publications aimed at the same slot. The original full-queue policy omitted incoming images. The revision replaces older pending images instead. These are different outcomes. Slot counters measure task opportunities, including unchanged screens, and cannot identify how many unique visible transitions were lost. The revised mean age of selected input samples at the panel task was between 54.2 and 55.3 ms before optical response. This is not a button-to-visible-action measurement.

The ideal panel in the offline model predicted zero misses even when given the actual observed completion gaps. The physical panel task skipped 14.9% of nominal opportunities. It may be busy preparing a grayscale update, servicing the physical driver or waiting on another task. These counters do not separate those causes. Do not infer uninterrupted visual playback from the CPU or audio results. Keep this opt-in until display scheduling and latency are resolved. Fleck remains the better raw execution reference with 37 ordinary intervals above 20 ms.

Both experiments used the same guest code. The two reference routes matched 99 and 18 checkpoints in simulation. Host differential tests matched pixel, dirty-mask and PCM streams and 19,200 raster snapshots. The board-only queue tests compared selected frames with full redraws, exercised saturation and checked audio sample ordering. These checks cannot establish equivalence to original hardware throughout a whole game.

From the repository root, compare the captures with the following commands. The text files alongside the traces contain the board-only counters. In the downloadable archive, clone the bundled source with `git clone source.bundle tree` and run `bash compare.sh` in the extraction directory.

```bash
cargo run --locked -- smoothness benchmarks/geometry/fleck.trace benchmarks/playout/{paced,paired}.trace
cargo run --locked -- schedule --observed --delay-us 18000 --audio-delay-us 45000 benchmarks/playout/{paced,paired}.trace
```
