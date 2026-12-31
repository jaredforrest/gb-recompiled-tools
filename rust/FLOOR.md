# Measuring the 15 ms execution budget on InkBoy

See [event-driven HALT and interrupt entry](IRQ.md) for the follow-up hardware test.

This experiment tests necessity. A miss with optional work removed means those removals alone cannot make this implementation meet the deadline. It does not bound the speed of a different compiler, scheduler or emulator.

## Reproduction

Use the Rust toolchains, driver tree and ESP-IDF environment in [PLAYOUT.md](PLAYOUT.md). Train on the **full** route as in [YELLOW.md](YELLOW.md). Set GAME to the private trained crate and OUT to an empty private scratch directory. The board run uses a prefix of the training route. The slice list selects every slice around the opening burst and regular samples across the route and lab. It has no effect on generated guest code.

```bash
set -euo pipefail
umask 077
head -51 compiler/tests/data/yellow-jp-v10.inc >"$OUT/rows"
{ seq 353 424; seq 1 89 10831; seq 6872 17 10831; } | sort -nu >"$OUT/slices"
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS=-Zlocation-detail=file,column
nu scripts/floor-build.nu "$ROM" "$GAME" "$OUT/rows" "$OUT/slices" "$OUT/build"
nu scripts/event-count.nu "$ROM" "$GAME" "$OUT/rows" "$OUT/events"
```

The scripts never flash a device. Use the existing [backup and restore procedure](PLAYOUT.md) with explicit authorization. Capture each board build separately through COMPLETE, including TRACE, DUAL and both CRC lines. A receiver must allow DUAL records after the frame trace. These diagnostics omit the live-input tail. Always restore and verify the original flash after testing.

From the repository root, with the four captures in stage order, run

```bash
cargo run --locked -- floor "$OUT"/{1,2,3,4}.trace
cargo run --locked -- floor "$OUT"/{1,2,3,4}.trace --first 353 --last 412
cargo run --locked -- dual-samples "$OUT/1.trace" "$OUT/4.trace" \
  "$OUT/build/4.nm" "$OUT/symbols.csv" >"$OUT/selected.csv"
```

The frame range is one-based and inclusive. The first burst frame is slice 364. The frame counter advances only on a completed frame. An interval can span multiple slices while the LCD is off. The over-guest-budget column compares each interval with its own guest dot count. A long interval can represent multiple nominal frame periods.

## Interpretation

1. Keep guest CPU, bus, timers, DMA, interrupts, PPU timing, pixel preparation, raster queue synchronization, audio scheduling and register accesses. Suppress drawing queued pixel jobs, advancing timed audio, packing and physical output. Some inline pixel work remains. This diagnostic mode alone is unsuitable for gameplay.
2. Draw the queued pixel jobs on both cores. Keep timed audio and physical presentation disabled.
3. Advance the APU, mix, resample and discard completed output blocks. No physical presentation.
4. Enable packing, panel updates and speaker playback. The panel stays at its normal priority. All stages initialize the same board peripherals before timing starts.

Each stage checks the same guest cycle counts and frame flags. The checkpoint signature covers the CPU registers, WRAM, cartridge RAM, VRAM, non-audio I/O, OAM and HRAM. Pixels are checked across stages 2–4 and generated sample counts across stages 3–4. Missing timed APU updates can affect games reading audio registers. Reject divergent routes. The signatures cannot detect every possible timing or state error.

The dual-core sampler observes the interrupted program counter at the OS tick. Inlined operations are charged to their enclosing function. Per-core percentages estimate where time is spent during selected slices, with sampling bias and instrumentation overhead. The instruction-bus counters are shared. Their misses measure events, not stall cycles. The simulator EVENTS columns are HALT waits, hardware ticks, PPU tick calls, single draw steps, batched draw runs, LCD STAT interrupts serviced, synchronization calls and interpreter fetches. Compare its row checkpoints against the trained reference before interpreting counts. Discard instrumented simulation times.

## Yellow measurements at 40 MHz

[Four recordings and simulator counts](../benchmarks/floor) cover the first 51 rows of the Japanese v1.0 route. Use that directory as OUT for the two floor reports above. Set the frame range to 6827–10784 for the lab. Symbol decoding needs a private matched ELF. The experiment reused the generated cartridge and CPU window from the earlier [scene experiment](SCENE_TIMING.md) with new diagnostic hooks. Freshly trained builds can have different code layouts. All four measured builds matched in both flash and IRAM executable sections. The clock checks read 39.989–39.993 MHz. Each boot retained the earlier I²C warning.

| Stage | Mean work | P99 | Above 15 ms | Opening mean | Lab mean | Lab above 15 ms |
|---|---:|---:|---:|---:|---:|---:|
| 1. CPU, bus, hardware timing and graphics preparation | 10.770 ms | 20.840 ms | 1,168 | 45.489 ms | 12.075 ms | 572 |
| 2. Add queued pixel drawing | 10.857 ms | 20.989 ms | 1,221 | 45.701 ms | 12.165 ms | 606 |
| 3. Add timed audio and mixing | 12.790 ms | 24.044 ms | 2,239 | 47.073 ms | 14.366 ms | 1,292 |
| 4. Add physical output and packing | 14.133 ms | 27.244 ms | 3,808 | 48.446 ms | 15.707 ms | 2,062 |

Each stage completed 10,784 intervals, including 3,958 in the lab. In stage 4, 2,100 intervals exceeded their actual guest time. The slowest single-slice frame took 53.853 ms. The longest multi-slice interval took 134.165 ms. The full run missed 3,327 buffered slice deadlines, dropped 194 audio blocks and skipped 1,230 panel opportunities. The frame timing and dual-core PC sample streams passed their CRCs. All 10,831 guest deltas and frame markers matched the host reference. All 51 gameplay signatures agreed. These are diagnostic runs with sampling and checkpoint overhead. One run per stage establishes the size of the problem, with limited precision for small differences.

### Opening and lab have different costs

The 60 consecutive frames 353–412 represent 70,224 guest dots each. Every one missed 15 ms in every stage. Stage 1 consumed about 1.82 million elapsed core cycles per frame against a 600,000-cycle target. The full build needs about 3.23 times its measured throughput for this burst, and 3.59 times for the worst single-slice frame. A pure speed improvement on the idle second core cannot remove the sequential work by itself.

During this burst 1,103 of 2,725 stage 1 core 0 samples fell in s3_tick_devices. Core 1 was in esp_cpu_wait_for_intr on 98.9% of samples. In the full build these numbers were 1,005 of 2,903 and 87.0%. The compiled simulator serviced 8,405 STAT interrupts, ran 47,634 HALT waits and called gb_sync 143,974 times in the burst. Its 51 checkpoints matched the scalar reference. Next investigate batching from one observable LCD event to the next during HALT and fusing interrupt entry and return paths. Preserve the IE and IF reads between stack writes and all timed memory effects.

In the lab there were zero STAT interrupts and about 68 synchronization calls per slice. In 275 selected lab slices of stage 4, PPU symbols accounted for 36.9% of core 0 samples and audio for 15.1%. Core 1 was waiting for interrupts on 46.3% of samples. Prioritize PPU bookkeeping and audio scheduling here. The incremental wall time for queued drawing excludes graphics preparation and overlaps work on core 1.

The interpreted cycle counter was 1,255,392 of 760,277,368 guest cycles in each run. A pure CPU-only run with interrupts and hardware timing removed would change the executed path. These measurements show the current implementation fails the target even under favorable conditions. They do not prove a hardware impossibility or establish an exact cycle cost for isolated CPU execution.
