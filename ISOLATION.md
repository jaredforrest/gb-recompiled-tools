# Four physical 40 MHz runs

The three isolated branches share revision 81c2428, based on 3393887. Only the common board harness adds counter reads. Keep the same game profile and 21 native regions across all builds. The archived run without counters met 15 ms on 23,612 frames.

| Revision | Change | ≤15 ms of 26,366 | Mean ms | p99 ms | Worst single slice ms | Guest misses |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 81c2428 | Control | 23,633 | 10.138 | 20.742 | 34.886 | 1,243 |
| 5717f6d | Place five hot functions in IRAM | 23,120 | 10.231 | 21.023 | 33.408 | 1,497 |
| 419e1ac | Reuse the tracked sprite index | 23,685 | 10.074 | 20.578 | 33.783 | 1,220 |
| 570c13b | Direct dispatch | 23,645 | 10.121 | 20.683 | 34.548 | 1,233 |

The strongest result came from sprite reuse. The 12-frame net gain from direct dispatch is smaller than the difference between the archived and instrumented controls. The direct table adds 129,760 app bytes. IRAM placement cut shared instruction misses 3.21% while costing 513 frames. The same 2,532 frames exceeded 15 ms across all four new runs. All 11 multi-slice frames are included. The longest sprite-run interval spanned 13 slices and took 156.409 ms. A single run per variant cannot establish small effects or whole-game performance.

All three variants matched the control and scalar replay at 117 checkpoints. The per-frame comparisons use CRC-checked board traces aligned on 26,426 slice boundaries. See the results archive for reproduction steps and per-scene tables.
