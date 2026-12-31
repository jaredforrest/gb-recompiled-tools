# Replay-core sampling and resident mode

The board runs the original InkBoy components, audio, panel, button polling and scripted inputs. See [setup](FRAME_DEADLINES.md) and the [compact control](COMPACT.md). Use a private directory outside the source tree and keep the same training inputs for both builds.

## Reproducing the experiment

Use the compact revision ca22130 for the full baseline. To add sampling to it, use sampler commit 46601a7 and regenerate its compact crate. Keep the full training route even if measuring just a prefix. The run here used the first 27 complete windows and the first 250 slices of window 28, which includes the previous worst single-slice lab frame.

```bash
export CART_PSRAM=1 INTERNAL_HISTORY=1 FAST_PACK=1 HOT_IRAM=1 SHARE_ROWS=1
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS="-Zlocation-detail=file,column"
FUNCTION_MODE=compact nu scripts/standalone.nu "$ROM" "$SYMS" private/compact
head -28 compiler/tests/data/main.inc | sed '$c{250,1,14},' >private/prefix.inc
REPLAY_ROWS=private/prefix.inc PC_SAMPLE=1 nu scripts/firmware.nu "$ROM" private/compact private/profile board
xtensa-esp-elf-nm -nSC private/profile/out/inkgb_rust.elf >private/profile.nm
IDF_TOOLS_PATH="$PWD/private/tools" python3 "$IDF_PATH/tools/idf_tools.py" install esp-rom-elfs
xtensa-esp-elf-nm -nSC private/tools/tools/esp-rom-elfs/20241011/esp32s3_rev0_rom.elf >>private/profile.nm
cargo run --quiet --locked --manifest-path ../Cargo.toml -- pc-samples private/compact.log private/profile.log private/profile.nm --per-frame private/sample-frames.csv >private/samples.csv
```

Run the analyzer from the latest revision of this branch. Keep a verified original flash backup. Capture serial output through COMPLETE. Include PCS and pcs_crc in the host recorder's accepted progress messages. PC records follow the original timing trace. Never use an ELF from another build to resolve PCs. A single row uses 260 bytes of external RAM per slice. Budget 1.54 MB for the prefix plus the normal trace.

The optional 1 kHz FreeRTOS tick hook uses the Xtensa FreeRTOS port's saved stack pointer and XT_STK_PC layout on CPU 0. This depends on the pinned IDF 5.4 port and main-task affinity. Recheck the ABI before changing platforms. The ISR only records a sample while the replay task is current and inside the measured interval. The task copies the small internal buffer to external memory after timing each slice. Saturation aborts the run. The host checks ordering, both CRCs, the clock and the guest slice boundaries. It groups frames by the original uninstrumented baseline. Fixed-period samples can alias with recurring work. Samples locate executing instructions, including stalls charged to those addresses. Inlined memory operations are attributed to their enclosing functions. These percentages do not directly measure data-cache stalls or optical refresh latency.

## Candidate

From the resident revision with the same exports, leave PC_SAMPLE and REPLAY_ROWS unset.

```bash
FUNCTION_MODE=resident nu scripts/standalone.nu "$ROM" "$SYMS" private/resident
nu scripts/firmware.nu "$ROM" private/resident private/board board
cargo run --quiet --locked --manifest-path ../Cargo.toml -- deadlines private/compact.log private/resident.log --require-all >private/paired.csv
```

Resident mode shares the one-level call guard in IRAM. It checks the target mapping before calling, then rechecks the current mapping, return PC, halt, budget and stop state. Absolute ROM reads and work RAM reads and writes use reserved intervals with timed fallbacks. I/O and cartridge control writes retain their original paths. HOT_IRAM also places the CPU window calculation, DMA address checks and auto-increment helpers in instruction RAM. The 21-tile background path reads both bitplanes with one aligned halfword load on little-endian Xtensa. Unaligned buffers keep byte reads. No changes to guest deadlines, frame skipping, audio rates or display waveforms are required.

## Profile

The complete prefix contained 5,907 slices and 5,858 completed frames. Of those, 593 missed the 15 ms target in the compact baseline. The capture yielded 55,533 interrupted PCs across about 57.95 seconds of task work. The first host capture timed out when it encountered the new packet type. Only the complete second capture with both CRCs intact contributes to the profile.

| Sample location | Passing frames | Late frames | Frames at least 20 ms |
| --- | ---: | ---: | ---: |
| Generated bodies and native loops | 29.6% | 35.3% | 37.4% |
| CPU helpers | 7.3% | 7.3% | 8.1% |
| Identifiable memory paths | 6.6% | 6.7% | 7.7% |
| Bulk memory operations | 5.0% | 6.8% | 6.0% |
| PPU | 17.9% | 20.3% | 18.5% |
| Audio | 20.8% | 11.8% | 10.4% |
| Timing | 7.5% | 5.6% | 5.1% |
| Presentation | 2.8% | 3.3% | 2.8% |
| Other and unresolved | 2.5% | 2.9% | 4.0% |

The late group had 10,993 samples. The largest named costs included s3_audio_block (982), complete_row (742), ppu_tick (576), gb_dispatch (387), source_words (245) and blit_tiles (196). The IDF chip ROM symbol map resolved 861 of 901 previously unknown late samples. These include memcmp (353), memcpy (195), memmove (109) and memset (86). The sample PC cannot distinguish which caller requested a copy or comparison. Only 40 late samples remained unresolved. The late group includes intervals spanning multiple slices. PC categories are a heuristic for symbols in this build. Never interpret 1 ms samples as an exact per-frame stopwatch.

## Verification

The application rebuilt byte for byte from the same inputs and toolchain. The linked 566 body symbols shrank from 1,326,136 to 1,175,159 bytes. The application shrank from 2,183,056 to 2,030,624 bytes. All 21 native regions had unchanged assembly.

The main and alternate simulator replays matched all 117 state and mono audio checkpoints against both the earlier build and the scalar replay. Simulator work changed by −0.701% on the main route and +1.258% on the alternate. The alternate peak rose 3.982%, so the strict simulated work check fails there. Do not infer speed on other routes from the physical main replay.

The Rust tests and replay analyzer tests passed, including a comparison of 2,048 aligned and unaligned tile rows. The scalar runtime matched SameBoy for 1,048,576 randomized instruction steps. The 13 Blargg CPU and instruction timing checks and 66 DMG-target Mooneye tests passed. All 13 audio and four memory timing checks passed. Eight OAM checks passed. The standalone OAM timing-effect diagnostic still gave no result on either core, so the strict hardware suite remains inconclusive. See HARDWARE_TESTS.md. None of these checks proves perfect accuracy on the whole cartridge.

## Physical results at 40 MHz

The complete candidate trace had 26,426 slices and 26,366 frames across 99 windows. All slice boundaries matched the compact run and host probe. Sampled frequencies were 39.984, 39.992 and 39.989 MHz. Both builds had external panel history. The existing I²C startup warnings were present. The first candidate recording stopped after window 73 when the host volume could no longer allocate files. The original firmware was recovered and verified before repeating the benchmark on a different volume. No partial timings were substituted.

| Metric | Compact | Resident |
| --- | ---: | ---: |
| Frames at or below 15 ms | 22,907 | 23,612 |
| Misses | 3,459 | 2,754 |
| Misses against guest dot count | 1,582 | 1,256 |
| Mean ms | 10.395 | 10.145 |
| 99th percentile ms | 21.434 | 20.821 |
| Worst single-slice ms | 36.696 | 34.783 |
| Longest completed interval ms | 156.901 | 156.444 |
| Cumulative excess seconds | 8.603 | 6.918 |

724 frames recovered and 19 newly exceeded 15 ms. The strict acceptance test fails. All 11 multi-slice intervals count. The longest spans 13 slices at opening frame 2. The worst single-slice frame is still 5,748 in the lab. Synchronous packing accounts for 1.158 ms there. Even subtracting packing time on every frame would leave 2,396 misses. Of the actual misses, 2,525 have 96 or more dirty rows. The measured improvement combines several changes and cannot establish the speedup from each individually.

The target measures emulation and synchronous presentation work, excluding deliberate pacing and physical panel latency. Only the main scripted route has a complete physical timing trace for this candidate.
