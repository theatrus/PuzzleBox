#!/usr/bin/env bash
set -euo pipefail

output=${1:-samples}
mkdir -p -- "$output"
puzzlebox --seed 42 --out-file "$output/two-piece.step"
puzzlebox --seed 42 --parts 4 --flip --core-solid --out-file "$output/four-piece.step"
puzzlebox --seed 42 --inside --test --core-height 22 --base-height 6 --out-file "$output/fit-test.stl"
