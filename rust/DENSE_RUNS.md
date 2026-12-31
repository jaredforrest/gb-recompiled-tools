# Dense tile updates and compiled direct jumps

The baseline is the wide configuration from c6328e8. This experiment uses the same scheduling patch, WRAM selection, original panel and sound drivers, raster worker, ROM, scripts and 40 MHz settings. All numbers are for one run per build. A route contains 26,355 ordinary frames and 11 longer multi-slice intervals. See ../SMOOTHNESS.md for timing definitions.

The renderer now stores each changed tile key while expanding that tile. On a one-tile shift, it moves the retained twenty words in the same direction as the cached view. On an interior change it leaves the identical ends untouched. A palette or size mismatch regenerates the entire interval. Short background fragments copy four decoded shades at once between aligned records. The test checks both scroll directions, edge-only changes, interior changes, palette changes and every fine scroll position against per-pixel decoding.

The optional host compiler mode reserves enough safe dots for a direct JR or JP and the preceding instructions together. Polling loops retain their checks. A short budget, stepping or an intervening event still uses the original instruction-level continuation. The new direct tails cannot introduce extra profiled memory sites. For profiled resident builds it also stitches adjacent entries from functions with at least eight instructions and 100 visits per eligible entry, keeping the existing limit of four entries. The generator uses no game-specific address or frame checks.

## Reproduce

Extract the archive, run `git clone source.bundle tree` and run `bash compare.sh` alongside the clone with Node and Cargo installed. This regenerates the timeline, HTML and CSVs from sanitized device traces. The paired probe supplies dirty rows and instruction counts. The timing columns come from hardware. Processing time excludes pacing and optical panel response.

For a private build, follow FALLBACK.md and SELECTIVE.md. Apply rust/priority.patch at repository root to match the benchmark. Use this final generation command from rust/ with the same profile and environment variables.

```bash
OUTLINE_RESIDENT=expanded WRAM_LIMIT=40 nu scripts/functions.nu "$ROM" private/training private/game
```

For the narrower stride build set OUTLINE_RESIDENT=jump instead, retaining the 1,000-visit cutoff and the minimum of 16 instructions for chaining. The stride application is 2,267,440 bytes. For the baseline use c6328e8 with OUTLINE_RESIDENT=all. Keep a separate clean baseline worktree and set BASE to its absolute rust directory. In the new rust directory run the checks below and follow SELECTIVE.md for both Xtensa replay routes and the board build.

```bash
cargo test --locked --offline
cargo test --locked --offline --manifest-path compiler/Cargo.toml
cargo test --locked --offline --manifest-path compiler/Cargo.toml --features direct-tail
cargo test --locked --offline --manifest-path compiler/Cargo.toml --features expanded-chain
nu scripts/check-raster.nu
for r in main alternate; do
  AUDIO_WORKER=0 nu scripts/check-raster-route.nu "$BASE" "$ROM" "compiler/tests/data/$r.inc"
done
```

Both full host pixel, dirty-mask and PCM streams matched. Two sets of 9,600 snapshots matched across immediate, deferred and parallel rendering. The compiler fixture checks full budgets and early exits with both JR and JP. The app uses 2,281,008 bytes, up 14,144 bytes from wide. The clock and backup checks in FALLBACK.md still apply.

## Results

| Build | Ordinary >20 ms | Pairs >20 ms | Excess ms | Worst ordinary ms | All >15 ms | Guest misses | All mean ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| Wide baseline | 51 | 0 | 72.701 | 27.839 | 876 | 380 | 9.057 |
| Stride direct jumps | 51 | 0 | 70.745 | 27.618 | 848 | 358 | 9.018 |
| Weave expanded chains | 47 | 0 | 70.819 | 27.678 | 881 | 382 | 9.063 |

All three had eleven multi-slice intervals over 20 ms. Weave recovered seven ordinary frames and added three. Its closest pair had just 40 microseconds of margin on frame 9060, versus 320 microseconds on stride. Stride recovered four and added four. Frame 5748 remained worst in all three. Exactly 43 ordinary frames exceeded 20 ms in every build. Of those, 29 were in the lab and 31 had all 144 rows dirty in the host probe. The full-row group contributed 52.226 ms of excess on wide, 53.302 on stride and 52.490 on weave. The renderer changes do not establish a dense-frame speedup. Neither comparison isolates the renderer by itself. Profile those 43 frames on both cores before extending chaining further. Timing differences this small require repeat trials.

Both temporary installs ended with a verified full flash restoration and home menu boot. Traces contain timing telemetry only. Do not distribute the game, generated cartridge code, firmware images or backups.
