# Timestamped InkBoy playback at 40 MHz

This opt-in board target implements the conservative [scheduling experiment](../SCHEDULE.md). The default build still uses the original mailbox. This is a benchmark firmware with the normal scripted route followed by twelve seconds of live board input. It does not install a launcher or replace the stock firmware permanently.

## Build and test

Use the toolchain and private training inputs from DUAL.md, SELECTIVE.md and CLIPS.md. Use the current modular checkout, without the legacy layout or priority patches. Use separate empty directories for generated crates and IDF builds. From rust/ run the following in Bash.

```bash
cargo test --locked --test playout
export RASTER=1 CLIP_JOBS=1 AUDIO_WORKER=0 PLAYOUT=1
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export OUTLINE_RESIDENT=jump WRAM_FUSION=1 WRAM_LIMIT=40 FUNCTION_MODE=resident
bash scripts/check-raster
bash scripts/functions "$ROM" private/training private/game
bash scripts/firmware "$ROM" private/game private/board board
for r in main alternate; do
  REPLAY_ROWS="compiler/tests/data/$r.inc" bash scripts/run "$ROM" private/game "private/$r"
done
bash scripts/check-replay "$ROM" private
```

Set WRAM_PROFILE to the matching private site counts, INK_DRIVERS to the InkBoy driver checkout and ESP_RUST to the Xtensa Rust bin directory. The firmware script applies the panel priority adjustment in the build directory. Keep the driver's panel scan cadence, speaker output and radio configuration unchanged. Only install with permission, two identical verified flash images and a live full-chip comparison. Restore and verify the complete image and check the home menu after temporary tests.

## How to read the counters

* Guest time accumulates at 4,194,304 dots per second. The scripted and live loops share one epoch. The 18 ms delay is added to output deadlines. Inputs are sampled before each slice. The producer still executes every guest slice. No early rebasing hides late work.
* Five packed image slots retain separate dirty masks. The panel task selects the latest due image at 33,334 µs intervals and copies changes into its stable history before releasing the queue. If full, it retains dirty rows for the next publication and counts the omitted image. No slot can be read and written concurrently.
* PLAYOUT reports peak signed schedule lag clamped at zero and the count above 18 ms in the scripted route. TARGET counts late publications of the newest image due in each nominal panel slot. SLOTS counts serviced and skipped deadlines, including live input and drain time. A repeated or unchanged picture need not indicate a missed deadline. Peak wake delay measures software wakeup, not optical completion. Sum of rounded-down poll ages in milliseconds divided by selections is a lower bound on average input sample age at selection.
* Audio is staged only during startup. The release threshold is 44 ms, allowing one scheduler tick of margin for the 45 ms target. The original driver consumes 512-sample blocks at 31,250 Hz. SOUND compares submission times with the nominal playback clock. The optional DRIVER counters require the instrumented InkBoy audio component and report blocks submitted, written and dropped. A successful write does not guarantee uninterrupted sound at the speaker.
* The Xtensa simulator checks the generated guest and emulated hardware. Board-only buffering is exercised separately in host tests and on the physical board. The main trace covers only the scripted route. The panel and sound totals include the subsequent live segment.
