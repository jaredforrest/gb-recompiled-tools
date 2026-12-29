#!/usr/bin/env bash
set -euo pipefail
dest=$(cd "$(dirname "$0")";pwd)
cargo build --release --locked --bin gbtools
b=${CARGO_TARGET_DIR:-target}/release/gbtools
g=benchmarks/geometry
recent=("$g"/{fleck,relay,wordpc}.trace)
"$b" schedule "$g"/*.trace >"$dest/all.csv"
"$b" schedule --observed "${recent[@]}" >"$dest/observed.csv"
"$b" schedule --timeline "$g/fleck.trace" >"$dest/timeline.csv"
for stress in 0 100 250 500 1000;do
 "$b" schedule --overhead-us "$stress" --delay-us "$(seq -s, 0 250 24000),16743" --audio-delay-us 45000 "${recent[@]}" >"$dest/cost-$stress.csv"
done
"$b" schedule --phases 256 --delay-us 0,16743 --audio-delay-us 45000 "${recent[@]}" >"$dest/phases.csv"
"$b" schedule --phases 256 --delay-us 18000 --overhead-us 250 --audio-delay-us 45000 "${recent[@]}" >"$dest/stress.csv"
"$b" schedule --delay-us "$(seq -s, 0 250 24000)" --audio-delay-us 45000 "${recent[@]}" >"$dest/sweep.csv"
"$b" schedule --phases 256 --delay-us 7000 --overhead-us 250 --audio-delay-us 45000 "${recent[@]}" >"$dest/fast.csv"
(cd "$dest" && rustc --edition 2024 dashboard.rs -o dashboard && ./dashboard)
