#!/bin/bash
# Compiles the simulation and towerlab with stock Rust, without Cargo or Rattle, and runs all tests.
# Run it from anywhere.
#   stock.sh        tests of every crate, then towerlab's hashes, compared with those of Rattle's build if there is one
#   stock.sh build  only the program, at sim/target/towerlab
# STOCK_OUT is another folder for the output, and STOCK_FLAGS are flags in place of the default ones.
set -euo pipefail
out=${STOCK_OUT:-$(dirname "$0")/target}
mkdir -p "$out"
out=$(realpath "$out")
cd "$(dirname "$0")/.."
# What is proved, without its contracts, which stock Rust doesn't know.
python3 sim/separation/stock.py "$out/separation/src"
python3 sim/separation/stock.py "$out/occupancy/src" sim/occupancy
# From the lowest crate up, each with its folder. Each may use all those before it.
crates=(elementary:sim/elementary math:sim/math tb_text:text flight:sim/flight pilot:sim/pilot ground:sim/ground
    separation:$out/separation occupancy:$out/occupancy shift:sim/shift controller:sim/controller)
programs=(towerlab:towerlab)

read -ra chosen <<<"${STOCK_FLAGS:--C overflow-checks=on}"
flags=(--edition 2024 -C opt-level=3 "${chosen[@]}" -L "$out")
# The Mac's old bash counts an empty array as unset.
externs=()
for entry in "${crates[@]}"; do
    name=${entry%%:*} root=${entry#*:}/src/stock.rs
    rustc "${flags[@]}" ${externs[@]+"${externs[@]}"} --crate-type rlib --crate-name "$name" -o "$out/lib$name.rlib" "$root"
    if [ "${1:-}" != build ]; then
        rustc "${flags[@]}" ${externs[@]+"${externs[@]}"} --test --crate-name "$name" -o "$out/${name}_tests" "$root"
        echo "$name:"
        "$out/${name}_tests" --quiet
    fi
    externs+=(--extern "$name=$out/lib$name.rlib")
done
for entry in "${programs[@]}"; do
    name=${entry%%:*}
    rustc "${flags[@]}" ${externs[@]+"${externs[@]}"} --crate-name "$name" -o "$out/$name" "${entry#*:}/src/main.rs"
done
[ "${1:-}" != build ] || exit 0

"$out/towerlab" hashes >"$out/stock-hashes.txt"
if [ -x bazel-bin/towerlab/towerlab ]; then
    bazel-bin/towerlab/towerlab hashes >"$out/rattle-hashes.txt"
    cmp "$out/stock-hashes.txt" "$out/rattle-hashes.txt"
    echo "hashes: the same as those of bazel-bin/towerlab/towerlab, last $(tail -1 "$out/stock-hashes.txt")"
else
    echo "hashes: not compared, since //towerlab isn't built"
fi
