# Dense DMG rows and conditional branches at 40 MHz

Open index.html in the results archive and choose the persistent set. It was defined before this trial as all 2,532 completed frames above 15,000 µs in the previous control, instruction RAM, sprite reuse and direct dispatch runs. Keep this set fixed even if the new build creates misses elsewhere. The sprite baseline alone missed 2,681 frames across 26,366 intervals. Of the persistent group, 2,346 had at least 96 dirty rows in the aligned host probe. The median had 128 dirty rows and visited 1,118 distinct instruction sites. The physical median synchronous packing cost in this subset was only 0.247 ms.

## Implementation

The starting point is 419e1ac with tracked sprite reuse. This trial keeps all 21 native regions and original driver settings. No previous instruction RAM body placement or direct-pointer dispatch is enabled. The experiment combines two changes, so one recording cannot separate their effects.

* The renderer joins adjacent aligned words from a 184-byte strip to copy the exact 160-pixel viewport. The largest offset is 23 bytes, so even the last joined word stays inside the strip. Work is grouped in eight-word blocks. Aligned and clipped copies and the scalar priority path retain their exact bounds. Fully opaque foreground sprite quartets no longer read the pixels they replace.
* In resident mode, the compiler considers a JR or JP conditional tail after eligible instructions at sites with at least 1,000 training visits. A reserved interval covers the taken branch. The untaken path refunds four guest dots. A delayed interrupt enable, single step, short interval or failed memory guard keeps scalar timing. Detected polling loops keep their original branch helper. The generated code contains 361 fused tails. Neither code path embeds route addresses.

The separate trial at 83eeb2f used a loop per output word. In simulation it increased total work on both routes. Its successor 69ac99c uses eight-word blocks. Simulated counts are not physical microseconds.

## Repeat

From the extracted archive, use Python 3.11 or later, Node.js and Git.

```bash
git clone -b perf/block8 source.bundle src
python3 analyze.py
node check.js
python3 src/scripts/cache_windows.py sprite.trace dense.trace >comparison.csv
python3 src/scripts/deadlines.py sprite.trace dense.trace --probe host.probe --require-all >strict.csv
```

The last command returns a failure for any missed target. Analysis requires matching CRCs, per-window totals, clocks, guest dots and completion markers. The trace files contain sanitized timing data. The graphics and site annotations come from the aligned host replay. No cartridge, symbols, generated game code, device identifier, backup or firmware binary is included.

Use README.md and FRAME_DEADLINES.md in src to configure the SDK patch, compiler and external drivers. Set ROM, SYMS, ESP_RUST, QEMU and INK_DRIVERS to local inputs. To build without flashing, from src run

```bash
set -eu
umask 077
mkdir private
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export FUNCTION_MODE=resident
cargo test --locked --offline
cargo test --locked --offline --manifest-path compiler/Cargo.toml
git worktree add --detach private/reference 419e1ac
bash private/reference/scripts/standalone "$ROM" "$SYMS" private/training
nu scripts/functions.nu "$ROM" private/training private/game
diff -qr private/training/xtensa private/game/xtensa
nu scripts/firmware.nu "$ROM" private/game private/board board
for r in main alternate;do
  REPLAY_ROWS="compiler/tests/data/$r.inc" nu scripts/run.nu "$ROM" private/game "private/$r"
done
nu scripts/check-replay.nu "$ROM" private
```

The replay compares CPU state, memory, framebuffer and audio digests at 99 main and 18 alternate checkpoints. Tests cover every scroll offset at all four byte alignments, taken and untaken jumps and short timing windows. CPU and hardware test logs matched the baseline. Nine other-model boot checks fall outside the DMG target. Blargg OAM timing_effect remains inconclusive on both SameBoy and this runtime. These checks cannot prove perfect hardware accuracy.

The physical firmware used 4c9de75, which changes only USB pacing after all measurements. An earlier capture lost a packet and was rejected. The rerun sends one record group every ten ticks after playback. Both installations require separately authorized temporary testing with verified backups and restoration. The board clock, same 99-window script, audio conversion, display pipeline and input settings are unchanged. Synchronous packing and submission are included. Intentional pacing and optical response are excluded. CPU clocks come from the 40 MHz configuration and cycle checks. Shared instruction bus counts are not stall times.

Main-route simulated work fell 1.78% overall and 2.82% on the persistent set. Main simulated p99 increased 12.25% and peak increased 11.38%. Alternate work fell 1.23%, p99 rose 6.45% and peak rose 0.86%. Both simulator speed gates therefore failed. See main.sim and alternate.sim for raw counts. Physical timings are reported separately.

## Physical results

The accepted capture used a 40 MHz clock and measured 39.992–39.993 MHz. The usual I²C startup warnings appeared. Both captures used the original panel and sound drivers, board buttons and scripted input. All 26,426 guest slice boundaries matched the scalar probe and previous recordings. The comparison uses one accepted hardware run of each build. Neither whole-game speed nor perfect accuracy follows from this sample. The app grew from 2,030,976 to 2,054,240 bytes.

| Metric | Sprite reuse | Candidate |
| --- | ---: | ---: |
| Frames at most 15 ms | 23,685 | 24,275 |
| Over 15 ms | 2,681 | 2,091 |
| Guest deadlines missed | 1,220 | 1,010 |
| Average ms | 10.074 | 9.804 |
| p99 ms | 20.578 | 20.098 |
| Worst single slice ms | 33.783 | 34.196 |
| Longest completed interval ms | 156.409 | 145.103 |
| At least 20 ms | 356 | 277 |
| Total excess seconds | 6.696 | 5.272 |

601 frames crossed into budget and 11 became new misses. Of the 2,532 persistent misses, 2,329 ran faster and 475 met budget. Of these recoveries, 454 had at least 96 dirty rows. Outside this set, 23 prior misses remained late and 11 new misses appeared. All 11 intervals spanning multiple slices remain above 15 ms.

The lab gained 128 on-time frames and the walk to Viridian gained 121. Frame 5,748 in the lab still took 34.196 ms including only 0.733 ms of synchronous packing. The host probe shows 1,488 distinct instruction sites, no halted dots and all 144 rows dirty. A useful next step is to sample this workload on the current revision with separate buckets for execution, bus access and scanline drawing. Sampling must remain separate from uninstrumented deadline runs.

After each installation, the full 8 MiB flash digest matched the verified original backup and the original home menu booted.
