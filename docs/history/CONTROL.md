# Control flow and physical registers

The default standalone function compiler stays on the [previous lowering policy](LOWERING.md). None of the experiments improved both replay totals against that build. The compatibility build remains the exact control. The current compiler still needs a private address map and matching profile.

## Reproduce

Follow [the function build guide](FUNCTIONS.md) for toolchain setup and private inputs. Generate each crate with a host Rust compiler, then build, audit and run both replays as in that guide, giving each mode its own output directories. Supply each pair of board ELFs and both log pairs to scripts/compare-builds. A nonzero exit is expected on these experiments. The previous default remains available with FUNCTION_MODE unset.

```bash
for mode in standard outline split link leaf; do
  FUNCTION_MODE="$mode" bash scripts/functions "$ROM" private/frequencies "private/$mode"
done
(
  export PATH="$ESP_RUST/bin:$PATH" RUSTC="$ESP_RUST/bin/rustc" KIT QEMU
  bash scripts/leaf-check "$BASE" private/leaf-test
)
```

* **outline** moves the scalar recovery path of multi-instruction runs into a separate cold helper. Its boolean result propagates early stops. In the most frequently visited function by summed site counts, static stack-relative word accesses inside the symbol fell from 424 to 273. The reference has 187. Work in extracted helpers is excluded from these static counts. Total simulated work rose.
* **split** separates infrequent entries in large mixed-frequency functions. A local transition can resume the hot loop. Other exits return to the dispatcher.
* **link** calls a known branch destination in another compiled function after the timed jump. Unknown mappings and failed guards return to dispatch. One shared nesting guard bounds chains, including cycles between functions.
* **leaf** lowers register ALU plus RET directly into windowed Xtensa assembly. The generator reserves a2 for context, a8 and a9 for temporaries and a10 and a11 for outgoing arguments. It calls existing arithmetic, ticking and return helpers. The assembler must preserve the requested encoding. A delayed interrupt enable is rejected at both entry and nested call boundaries. Unsupported cases retain ordinary lowering. Only one additional function qualified on the supplied map. LLVM still determines physical assignment for general Rust bodies.

The leaf fixture builds synthetic functions for all eight ALU operations with all seven register sources. It compares both entries, early stop and an exact event boundary against the single-step interpreter. The fifth case verifies refusal of a pending EI without changing PC, budget or pending state, then uses the interpreter. All 8,960 cases passed, including 1,792 refusal cases. This is an offline test with the private simulator seed.

## Interpreting the comparison

The new lowering.csv columns compare branch and return instruction positions, mnemonics and relative direct targets. Indirect targets are unresolved. The runtime literal column compares counts by resolved gb_ and gbrt_ symbol names loaded through L32R. These diagnostics complement the existing register, call, frame, stack access and byte comparisons. Neither determines semantic equivalence. A 27-instruction ALU leaf matched the reference sequence, registers and control flow after accounting for literal displacements. That makes four matching body symbols under that diagnostic, including three aliases of one return routine. No body passed strict linked byte equality. The original nine native loops retain identical bytes at different addresses.

An LLVM experiment enabled local reassignment and speed-oriented spill splitting. All executable sections and all replay counters matched the default standalone build. Other exploratory builds outlined longer traces or checked pending EI inside the arithmetic leaf. Only the four selectable experiments and standard backend are retained. The metrics below include the exploratory builds.

## Results

Positive gaps mean more work than the optimized reference. All runs used 40 MHz application and bootloader configurations. The simulator uses one active core, internal RAM and checksum sinks. A slice is not a display frame. The tests do not establish board speed or accuracy for every possible game state.

| Experiment | Main work gap | Alternate work gap | Main maximum | Alternate maximum | App bytes |
|---|---:|---:|---:|---:|---:|
| standard | +1.272% | +4.136% | 262,196 | 306,846 | 2,762,848 |
| outline | +3.770% | +5.077% | 274,286 | 302,355 | 2,786,576 |
| Outlined traces | +3.922% | +3.065% | 274,301 | 298,729 | 2,786,624 |
| LLVM allocator settings | +1.272% | +4.136% | 262,196 | 306,846 | 2,762,848 |
| split | +2.678% | +4.484% | 256,035 | 302,554 | 2,816,768 |
| link | +1.976% | +5.153% | 257,501 | 302,537 | 2,768,976 |
| Local EI guard | +4.074% | +2.393% | 277,722 | 297,758 | 2,762,880 |
| leaf | +4.663% | +5.786% | 270,546 | 307,989 | 2,776,960 |

All 99 main and 18 alternate recorded checkpoints matched for every build. The private archive includes the four selectable experiments as flow-MODE.trace and flow-MODE-alt.trace in measurements. The standard traces retain the lowering names. Per-symbol reports, cartridge data, generated code and firmware are excluded.
