# Locating expensive DMG frames

A frame ends at frame_done. A scheduler slice can end earlier, especially during LCD transitions. Carry work and dots across slices and controller rows until the next completed frame. A 70,224-dot frame allows 16.742706 ms, about 669,708 CPU cycles at 40 MHz on the emulation core. Each CSV row uses the actual dot count. The guest deadline is distinct from panel refresh and end-to-end input latency.

## Hardware

Use the toolchain, drivers, private inputs and storage precautions in README.md. Create a fresh private/game using scripts/standalone. For a comparison with the tagged measurements, export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column before the builds. Both switches default to zero. Keep the ROM, symbol file, training and controller rows identical.

```bash
FAST_PACK=0 INTERNAL_HISTORY=0 bash scripts/firmware "$ROM" private/game private/control board
FAST_PACK=1 INTERNAL_HISTORY=0 bash scripts/firmware "$ROM" private/game private/pack board
FAST_PACK=0 INTERNAL_HISTORY=1 bash scripts/firmware "$ROM" private/game private/history board
bash scripts/audit private/control private/pack private/history
python3 scripts/test_frames.py
```

The pack experiment advances two pointers through eight output bytes per iteration. In the linked Xtensa code the loop executes 37 instructions per eight bytes versus 52 for two iterations of the original loop. This excludes mask scanning, calls, scheduling and stalls. The history experiment requests 5,760 bytes of internal memory for the previous packed image only when at least 12 KiB more is free after driver setup. It falls back to PSRAM on allocation failure. Check panel_history_internal=1 before attributing a difference to placement.

After a separately authorized benchmark, save the serial output through COMPLETE. The trace drains after scripted playback and live input. It contains only timing records for the scripted part. Decode one run per file.

```bash
python3 scripts/frames.py private/control.log > private/control.csv
```

The decoder checks reported clocks, record order, CRC, count, per-window dots, completed frames, late slices and peak work. It rejects an unfinished last frame. Work includes the synchronous presentation call and excludes deliberate pacing. Packing is included in work. Gap includes time between completions such as sleeps. Positive margin means spare time. Near means 90% through 100% of budget, late means above 100% and below 130%, and severe means at least 130%. Rank by ascending margin_us. Check frame, window, last_slice and dots before pairing runs. Repeat with reversed order and inspect both new misses and recovered frames before adopting a change.

## Offline

Use the main and alternate logs from scripts/refactor-build. Run from this revision with the same ROM. The probe uses the scalar runtime's frame boundaries and checks the fast dirty-row packer against full reference packing at every completed frame, rotating all three buffers. It does not model concurrent scheduling.

```bash
set -eu
for route in main alternate; do
  FRAME_TRACE=1 bash scripts/scalar-replay "$ROM" "compiler/tests/data/$route.inc" > "private/$route.probe"
  python3 scripts/frames.py "private/build/$route/run.log" --probe "private/$route.probe" > "private/$route.csv"
done
```

The analyzer requires matching state and audio checkpoints, guest tick totals and ordered slices. It groups simulator counts using the host boundaries. The simulator log does not independently identify those boundaries. Sort by descending work_per_70224 for workload screening only. QEMU CCOUNT deltas include virtual timing effects and omit the physical display pipeline. Do not convert them to MHz, milliseconds or deadline percentages.

## Testing a 15 ms work target

The control for this experiment is revision 9381acd on perf/frame-deadlines with all board switches off. Use a fresh checkout of each revision to regenerate the private cartridge crate. Keep the same target flags, training inputs, symbols, drivers and SDK. Use the commands in README.md to set up the build environment.

```bash
set -eu
umask 077
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
bash scripts/standalone "$ROM" "$SYMS" private/game
FAST_PACK=1 SHARE_ROWS=1 HOT_IRAM=1 CART_PSRAM=1 INTERNAL_HISTORY=1 \
  bash scripts/firmware "$ROM" private/game private/combined board
bash scripts/audit private/combined
xtensa-esp32s3-elf-nm -SnC private/combined/out/inkgb_rust.elf >private/symbols
```

Each switch is independent. CART_PSRAM tries zeroed external memory for guest cartridge RAM of at least 8 KiB, with normal allocation as fallback. This leaves internal space for the CPU, display and driver tasks. The ROM still uses flash mapping. Check cart_psram and panel_history_internal in the UART log. HOT_IRAM places the dispatcher, interrupt entry, timed bus helpers, timer and selected PPU routines in instruction RAM. Verify their linked addresses with the symbol listing. Instruction RAM and internal data share a limited memory budget.

SHARE_ROWS uses the same producer, worker and reclaim protocol. With at least 64 dirty rows, the worker receives the first seven sixteenths of them in scanline order. Its share can end partway through a mask word. The producer handles the remainder or finishes both parts if the worker has not claimed the job. The framebuffer is immutable until the join. Guest-device timing, audio generation and panel cadence are unchanged. FAST_PACK selects the eight-byte inner loop.

Capture through the trace checksum and COMPLETE. Do not flash this layout over stock storage without a verified recovery procedure. Compare only complete runs with the same input and hardware clock.

```bash
python3 scripts/test_frames.py
python3 scripts/deadlines.py private/control.log private/combined.log > private/paired.csv
```

The strict target is work below 15,000 microseconds. Exactly 15,000 misses it. A guest deadline miss is a separate comparison against actual elapsed dots. Multi-slice frames accumulate all work since the last completed frame even across LCD-off stretches. The single-slice summary helps distinguish those long intervals. Both measures exclude intentional pacing. Neither measures completed optical panel transitions. Pairing checks all guest slice durations and frame flags. It cannot check guest registers or pixels from the board trace alone. Repeat the scalar probe on both routes to compare packed pixels and the simulator checkpoints.

For a host workload breakdown, set FRAME_TRACE=1 as above and pass
`--probe private/main.probe` to scripts/deadlines.py. A P record counts ROM fetches
that reached the scalar interpreter hook and distinct bank/PC pairs between
completed frames. Helpers can bypass the hook. These counts describe guest
workload and cannot measure instruction cache misses directly. The comparison
checks the probe's window, guest ticks and frame flag at every slice before
joining the extra columns.
