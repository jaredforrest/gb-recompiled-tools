# InkBoy Rust recovery

The import keeps the original host tools at the root and the tested runtime from a7a22dc and updated Rust analysis tools in [rust](rust). All 36 historical Rust commits are ancestors of the import. Alternative experiments are preserved in history. Their changes can conflict or regress performance, so the working tree uses the fastest measured configuration. The names below describe the original experiments. Only main is needed on GitHub.

For an isolated historical checkout, run this from the repository root with a fresh destination. The historical checkout has the Rust project at its root. Substitute any commit from the table to inspect another experiment.

```bash
git worktree add --detach ../inkboy-tested a7a22dc
```

The tag `dmg-correctness-v1` preserves the correctness baseline. The repository excludes the commercial cartridge, symbols, generated game code, firmware binaries and device backups. Supply local inputs and external drivers as described in [the build guide](rust/GEOMETRY.md#build-privately).

## Reproduce the benchmark analysis

With current stable Rust, Cargo and Node.js, run these commands from the repository root. The measurements and scripted input are included. No cartridge or device is required for the analysis.

```bash
(cd benchmarks/geometry && node ../compile.ts)
cargo run --locked -- geometry benchmarks/geometry
cd benchmarks/geometry
node check.ts
```

Open the generated index.html locally. The analysis checks the six recorded traces and rebuilds the paired frame tables. These measurements cover the scripted route and do not guarantee performance throughout an entire game.

## Historical revisions

| Original branch | Commit |
| --- | --- |
| `master` | `c70e04a5a26c3b635ecf3d14933f030204528ca1` |
| `perf/block8` | `ddf1b43c80b86d136a206afc90fc084d0721bcb9` |
| `perf/cache15` | `b8aa7ab864ce936c73540ed07fd2c0de27dcd491` |
| `perf/compact15` | `ca22130ed453792ff5f0f9a21c3b4521829ed23c` |
| `perf/compactmix` | `e0cf14093a7a22d52e3dd9bef788408071ca5d73` |
| `perf/dense15` | `83eeb2f6e09cfa2c1efe0d401cf91e8375fbc80c` |
| `perf/dmg-bus` | `1226e5819995c2f415fb9f4afef309611f7093b6` |
| `perf/frame-deadlines` | `9381acd32031f7cb14994ffc7eae566776b2bebe` |
| `perf/fullpc` | `3896067731d51887e73727637f8cf7c9c13262ae` |
| `perf/geometry` | `a7a22dc86b4362a0a74a19a5cbc4a4c70723a283` |
| `perf/iso-direct` | `570c13b5b327d08c740d7364474ef711a9dc5e92` |
| `perf/iso-iram` | `5717f6d1fb1d2b58534dddabe9bebc55b467dd87` |
| `perf/iso-sprite` | `419e1acefcbefa1e0597c2b48f25b085222b4226` |
| `perf/isolate15` | `2f311c01117348fa4e194a8ba5666e05958ac739` |
| `perf/mixcpu` | `d5ea5247f389756e713161f7d9408b294dcde43a` |
| `perf/native15` | `6fbe725d3075382b694ca0bafc1a50118fab1323` |
| `perf/next15` | `fd1a08de954151fa8394c39f913c85fd36cf8a03` |
| `perf/pc15` | `3393887fe95aba47f27bc8133456f15d7b6a97b2` |
| `perf/raster` | `c8a8f11869a9510b025257f7a1eeddad350e54e7` |
| `perf/rasterprobe` | `a3924e8245a8e77526beb957c5cafa07e70228a0` |
| `perf/spans` | `3d12a1c262b0e023976722d992bd0dcb906893ef` |
| `perf/under15` | `1d8746a89a87d74196f32009c20227caa793fc9a` |
