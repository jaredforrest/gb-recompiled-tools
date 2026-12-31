# Moving event fallbacks out of compiled instruction runs

The profiled resident emitter already checks whether a group of instructions fits before the next hardware event. Keep the successful path in the body and emit the existing scalar sequence in a cold function when the check fails. Propagate its early return to the caller before executing any continuation. The address-dependent prefixes stay inline because a failed address guard can be common. The selection does not consult a game name, PC, timing trace or frame number. The top 40 work RAM sites still come from a private training profile.

## Reproduce

Start from the repository root. A source bundle can be opened with `git clone source.bundle tree`. Run `bash compare.sh` from the extracted directory beside that clone with Cargo and Node available. This reads the sanitized board traces and regenerates the two explorers, frame comparisons and totals. No cartridge is required for analysis.

To rebuild privately, create a clean worktree, apply the benchmark scheduling patch with `git apply rust/priority.patch`, then change into rust/. Follow SELECTIVE.md using the same trainer, SDK and original drivers. Keep the profiling and zero-limit checks unchanged. For the final game generation command only, choose one line below per clean build.

```bash
WRAM_LIMIT=40 nu scripts/functions.nu "$ROM" private/training private/game
OUTLINE_RESIDENT=1 WRAM_LIMIT=40 nu scripts/functions.nu "$ROM" private/training private/game
OUTLINE_RESIDENT=all WRAM_LIMIT=40 nu scripts/functions.nu "$ROM" private/training private/game
```

The three options are priority (baseline), edge (two or more instructions), and wide (also eligible single instructions). The switch affects the host compiler only. It requires a profile to change code generation. Neither the optional scheduling patch nor the outlining switches are enabled by default.

Run these checks in rust/ before hardware testing.

```bash
cargo test --locked --offline
cargo test --locked --offline --manifest-path compiler/Cargo.toml
for mode in outline-resident outline-single; do
  cargo test --locked --offline --manifest-path compiler/Cargo.toml --features "$mode"
done
```

Verify both simulated traces against the scalar reference. For physical runs use the 40 MHz raster configuration, both cores, internal panel history, fast pack, shared rows, hot IRAM, PSRAM cartridge and AUDIO_WORKER=0. Save and compare two full flash reads before temporary installation. Verify the restored image over all 8 MiB and confirm return to the menu. The supplied traces measure processing time on the device. Optical panel response and unplayed game paths are outside the measurement.

## Full route

An ordinary frame has exactly one slice. A run of three ordinary frames strictly over 20 ms counts as two adjacent pairs. Any multi-slice frame breaks a streak. All 26,366 intervals count toward the 15 ms goal. Excess is the sum of positive differences from 20 ms for the 26,355 ordinary frames. Completion gaps include pacing and reporting. See ../SMOOTHNESS.md for backlog accounting.

| Device capture | App bytes | Ordinary >20 ms | Pairs >20 ms | Total excess (ms) | Worst ordinary (ms) | All ≤15 ms |
|---|---:|---:|---:|---:|---:|---:|
| priority | 2,081,552 | 75 | 2 | 111.408 | 27.967 | 95.320% |
| edge | 2,121,056 | 52 | 0 | 76.999 | 27.417 | 96.461% |
| wide | 2,266,864 | 51 | 0 | 72.701 | 27.839 | 96.678% |

Wide moved frames 5790–5792 to 19.205, 17.269 and 18.932 ms. It recovered 26 ordinary frames and introduced two misses. Of its 51 misses, 47 also missed with edge. Frame 5748 still needs 7.839 ms removed. Its pack step took only 0.686 ms. Of the 51 misses, 34 are in the lab and 32 changed all 144 rows according to the paired host probe. The closest pair is 9059–9060 at 22.230 and 19.681 ms. The margin on that second frame is small enough to warrant repeat measurements.

Use wide as the next experimental baseline for aggregate performance. Edge uses less flash and recorded a lower worst ordinary time. All three runs have eleven multi-slice intervals above 20 ms. Peak estimated backlog rose from 15.398 to 15.762 ms for wide at frame 6. Neither new build guarantees zero pairs on repeats or on the rest of the game. Each configuration was measured once. All 99 main and 18 alternate simulated checkpoints matched the host for both options. The combined compiler reproduced the generated input trees for both board builds byte for byte. This checks the tested routes, without establishing accuracy in every possible state.
