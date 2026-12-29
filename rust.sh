#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
mkdir -p build
variant=binary
if [[ ${PROFILE:-0} == 1 ]]; then variant=profile; fi
flags=(--cfg native_history --cfg idle_encoding --cfg block_history --cfg small_blocks --cfg fleet_packing --cfg constant_blocks)
if [[ $variant == profile ]]; then flags+=(--cfg game_profile); fi
rustc "${flags[@]}" -O -A dead_code --edition 2021 --test src/lib.rs -o build/tests
./build/tests --nocapture
rustc "${flags[@]}" --edition 2021 --crate-type staticlib --target riscv64gc-unknown-linux-gnu -C opt-level=3 -C panic=abort -C codegen-units=1 src/lib.rs -o build/libbeagle-$variant.a
