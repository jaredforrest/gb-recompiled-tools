# Native WRAM code and audio offload at 40 MHz

Baseline revision 3393887 used resident mode and 21 native regions. The new resident policy considers loops from 64 observed entries, previously 950. The same control-flow, guard, protected address, size and instruction checks still apply. For this training trace it emitted 44 regions. A lower profile threshold changes selection only. It cannot bypass a guest event.

The Xtensa emitter now covers register and immediate stores through HL, register loads from HL and ALU operations using the pointed byte. HALT stays outside the native path. Guards require bank-one work RAM, check the address before touching memory and preserve timed fallbacks. Exit code omits stores of registers that no block writes. The compiler still generates 566 function bodies.

PPU comparisons use aligned words for matching OAM, line keys and tile spans. Misaligned or trailing bytes are compared exactly. The strip comparison supports a one-tile shift in either direction. No hashes replace byte equality. The tests exercise every byte position, alignment and length through 160 bytes.

## Audio handoff

AUDIO_WORKER=1 leaves guest APU execution, high-pass filtering and stereo-to-mono averaging on core 0. The original 625/882 conversion and 512-sample driver submission run on core 1 alongside packing. A producer fills a 256-sample buffer, then publishes a copy into one mailbox. It must wait for ownership before reusing the mailbox. The worker processes samples in order and signals completion with a release store. A wakeup can also mean a packing request, so both sides check the corresponding atomic state. The final partial input block is drained before playback stops. The device reports sent and consumed counts including live mode.

The new staging block can add up to 5.8 ms at 44.1 kHz before queueing, plus any scheduling delay. Sample order and emulated timing are preserved. An equal count does not prove uninterrupted acoustic playback. The simulator runs the same converter synchronously and drains partial input at each checkpoint so the original mono digest can be checked. Its work count includes conversion and cannot model concurrency. The board measures emulation-core work including waits and synchronous packing. Time spent independently on the other core, pacing and panel response are outside that measurement.

## Reproduce

Follow README.md and FRAME_DEADLINES.md to configure the patched SDK, Rust toolchain, pinned drivers, QEMU and local inputs. Use a fresh private directory. Build the native oracle separately without audio offload.

```bash
set -eu
umask 077
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
FUNCTION_MODE=resident bash scripts/standalone "$ROM" "$SYMS" private/game
AUDIO_WORKER=0 bash scripts/native-check private/game "$ROM" private/oracle
export AUDIO_WORKER=1
bash scripts/firmware "$ROM" private/game private/board board
for route in main alternate; do
  REPLAY_ROWS="compiler/tests/data/$route.inc" bash scripts/run "$ROM" private/game "private/$route"
done
bash scripts/check-replay "$ROM" private
python3 scripts/deadlines.py private/baseline.trace private/native.trace --require-all >private/paired.csv
```

For the last command use two complete board recordings from identical inputs. Do not install a temporary partition layout without a verified original backup and recovery path. The baseline uses AUDIO_WORKER unset and the earlier revision. The test hardware retains the original InkBoy panel and audio drivers. Wi-Fi, Bluetooth and frequency scaling remain off.

For the comparison with the worker disabled, generate the same resident crate, use AUDIO_WORKER=0 on the firmware and simulator commands and select fresh build directories. This still uses both cores for display packing, the original asynchronous I²S driver and the panel. The audio switch changes output conversion and handoff, independently of the native region selection.

## Validation

The worker image reproduced byte for byte from a second standalone generation. Both configurations used identical native assembly. The native oracle executed 11,264 randomized states across 44 actual Xtensa routines in QEMU. Of these, 9,947 made guest progress. Each entry also received an insufficient-budget test. All comparisons against the interpreter passed.

The main and alternate replays matched 117 state and mono checkpoints in each build against the scalar reference and baseline. The strict simulator work check passed for local conversion, with total work down 2.384% and 2.986%. It failed for synchronous simulation of the worker code, up 2.885% and 5.012%. QEMU cannot assign a wall-clock speedup to independent cores. Audio digests cover completed driver blocks and cannot attest to speaker quality or delivery time.

The runtime passed the randomized SameBoy comparisons, DMG-target CPU and timer checks, 13 audio tests and four memory-timing tests. The original standalone OAM diagnostic still returned no result on either emulator. The strict hardware suite remains inconclusive for that case. The separate bounded-output diagnostic passed. See HARDWARE_TESTS.md for test scope.

The offload capture reported 20,036,381 submitted and consumed input samples, including the live segment. The producer entered its wait loop 34,871 times. Coalesced notifications and earlier pending notifications can cause immediate returns, so that count does not measure blocked time. A single mailbox limits backlog but couples the producer to the availability of the shared packing worker.

## Physical results

Both candidates ran on the same InkBoy at 40 MHz. The clocks sampled 39.990–39.993 MHz. Both emitted the pre-existing I²C startup warnings. The prior baseline and both candidates each contributed one complete, checksum-verified physical replay of the same 99 windows. The 26,426 slice boundaries matched each other and the scalar probe. No frames were excluded.

| Metric | Baseline | Native with local audio | Native with audio worker |
| --- | ---: | ---: | ---: |
| App bytes | 2,030,624 | 2,039,376 | 2,040,192 |
| Frames at or below 15 ms | 23,612 | 23,558 | 23,237 |
| Misses | 2,754 | 2,808 | 3,129 |
| Guest deadline misses | 1,256 | 1,231 | 1,518 |
| Mean ms | 10.145 | 10.131 | 10.379 |
| 99th percentile ms | 20.821 | 20.629 | 20.936 |
| Worst single-slice ms | 34.783 | 33.524 | 32.930 |
| Worst interval ms | 156.444 | 156.529 | 153.292 |
| Frames at least 20 ms | 375 | 358 | 407 |
| Total excess seconds | 6.918 | 6.817 | 7.934 |

The strict acceptance gate fails for every build. All 11 multi-slice intervals exceeded 15 ms. Opening frame 2 spans 13 slices. Lab frame 5,748 is the slowest single slice. The local candidate recovered 128 frames but lost 182. The worker lost a net 321 additional frames relative to local conversion. Keep the worker opt-in. The prior perf/pc15 revision remains the best measured build for the requested cutoff. Single runs cannot establish statistical significance for small differences. These comparisons isolate the audio configuration at build level, but cannot distinguish native expansion from changes to PPU comparisons, layout or caching.
