# Offline scheduling at 40 MHz

This Rust simulator replays measured work, including existing overlap across cores, audio computation, packing and submission. It leaves firmware and guest behavior untouched. It tests a timestamped presentation queue against a nominal display clock. It cannot establish physical panel speed, input responsiveness, APU correctness or I²S continuity.

## Interactive dashboard

Download [the standalone dashboard](benchmarks/schedule/index.html) and open it locally. It shows offline projections. The [physical test](rust/PLAYOUT.md) met the delayed emulation deadlines but the actual panel task skipped 14.9% of its slots. This simulator assumes an available panel at every slot.

To regenerate the dashboard from a repository checkout, run the following from the root with Cargo, Bash, GNU seq and Node installed.

```bash
bash benchmarks/schedule/run.sh
(cd benchmarks/schedule && node check.js)
```

## Reproduce without a cartridge

Run from the repository root with Rust and Cargo. The CSV columns use microseconds unless stated otherwise. The default sweep includes zero, half, one and two DMG frames plus the minimum delays rounded up to whole microseconds.

```bash
cargo test --locked --bin gbtools
cargo build --locked --release --bin gbtools
b=target/release/gbtools
g=benchmarks/geometry
recent=("$g"/{fleck,relay,wordpc}.trace)
"$b" schedule "$g"/*.trace >all.csv
"$b" schedule --observed "${recent[@]}" >observed.csv
"$b" schedule --timeline "$g/fleck.trace" >timeline.csv
for delay in 7000 18000; do
  "$b" schedule --phases 256 --delay-us "$delay" --overhead-us 250 \
    --audio-delay-us 45000 "${recent[@]}" >"phase-$delay.csv"
done
```

The standalone download includes a source bundle. Extract it, run `git clone source.bundle tree`, then `cd tree && bash ../run.sh && cd ..`. Run `python3 dashboard.py` and optionally `node check.js` in the extraction directory. The HTML opens locally with no network connection.

## Model

* Input logs must pass the trace CRC, row counters, 40 MHz configuration and measured clock checks. Multi-log comparisons require the same guest boundaries. The 19 logs represent different builds on the same route. Some include profiling. They are not independent tests of different game content.
* One slice starts at the later of the previous finish and the guest start time. Poll the input at that point, charge all measured work plus optional overhead, then continue in order. Guest time advances by recorded dots divided by 4,194,304. No rounding occurs before export. A delay moves output deadlines, never the emulated clock. All 26,426 slices and 26,366 completed intervals, including 11 multi-slice intervals, are retained.
* In observed mode, accumulate the recorded completion gaps, with a minimum of the work duration. Infer poll time by subtracting work. This includes the original sleeps and reporting, with no extra charge for them. A new scheduler may have different contention or wake delays. Neither mode invents savings from reassigning work between cores. Per-slice critical paths for each core were not recorded.
* A slot at guest target plus video delay selects the newest completed frame with guest timestamp at or before the target. A miss means the ideal due image was unavailable, even if an older image was ready. Repeats include intentional holds when no new image is due. The first eligible target starts the count. The last slot drains the last target. An unfinished final image counts as a miss. The two periods are 33,334 µs from the driver and 140,448 guest dots (about 29.864 Hz). Phase is the initial target offset within one period. Each sweep covers fixed offsets, without per-slot jitter.
* The peak number of pending images counts completed images since the last selection before discarding obsolete ones. Actual storage also needs producer and scanout ownership. A timestamped queue would differ from the current latest-image exchange. The mailbox comparison always selects the newest completed image regardless of guest timestamp, at the same nominal period and initial phase without the added delay.
* Poll age measures the average age of each newly selected image's final input poll. Mean press time integrates uniformly distributed held presses between consecutive selected polls until the first slot containing a subsequent poll. Worst press time includes LCD transitions. This is a proxy for input availability, assuming immediate game response. It omits physical button scanning, guest logic and optical response. Different inputs can also change the amount of work.
* For audio, derive 44.1 kHz samples from cumulative dots, resample by 625/882 and group into 512-sample blocks at 31,250 Hz. Assume each full block arrives only at the finish of its producing slice. Count a late block if it misses its ideal playback start. Pending blocks exclude playback already in progress. This is a separate playout model with no driver or DMA stalls. The required delay is total time from guest epoch, not a delay to add on top of existing buffering. Actual block arrival, clock drift and speaker latency need hardware timestamps.
* A slice deadline measures finish against guest end plus video delay. A panel deadline samples only images due on that clock. Zero panel misses can coexist with late slices. None of these measurements reduces raw frame work or guarantees every frame under 15 ms.

## Results

| Capture | Minimum delay for all slices | With 250 µs extra per slice | Audio minimum with extra cost |
|---|---:|---:|---:|
| Fleck | 15.792 ms | 17.542 ms | 42.991 ms |
| Relay | 15.774 ms | 17.524 ms | 43.670 ms |
| WordPC | 15.583 ms | 17.333 ms | 43.415 ms |

Figures round up to whole microseconds. The largest backlog occurred at frame 6 in each of these captures. Nine of the 19 historical captures fit a single DMG frame of video delay without added overhead.

For the **first hardware candidate**, keep the original panel period, delay video 18 ms and target a total audio start time of 45 ms. With 250 µs added to every slice, all three recent recordings met every slice, panel and audio deadline at all 256 phases of both display periods. Up to four images and three audio blocks were pending. At 500 µs extra, each capture missed one slice. With only the recorded work, 16 ms of video delay sufficed across the three builds.

Fleck at the original cadence, phase zero and 250 µs extra had zero misses in 13,270 slots including 22 repeated selections. Estimated mean press to slot was 59.87 ms versus 34.47 ms for the free-running mailbox in the same model. Worst press to slot was 251.34 ms including transitions. The audio and video clocks have different delays. The potential 27 ms offset must be evaluated alongside actual panel and audio latency.

For a **lower latency experiment**, use 7 ms video delay and the two-DMG-frame period. At phase index 97 of 256 (12.688 ms), Fleck averaged 45.34 ms press to slot. All three captures met every panel deadline for indices 81 through 113 with 250 µs extra and 45 ms audio delay. At the center Fleck still had 18 late slices and 11 late completed intervals. Across all phases, 440 of 768 build and phase combinations had a panel miss. The favorable range was found on these recordings. Avoid relying on it without held-out routes, phase control, audio synchronization checks and hardware measurements.
