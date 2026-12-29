#!/usr/bin/env bash
# Generate the four Lua fixtures with tests/compat.py first.
set -eu
cd "$(dirname "$0")/.."
for name in 0 1 double-0 double-1; do test -s "build/lua-$name.txt"; done
rustc --edition 2021 -O -A dead_code --test src/lib.rs -o build/lua-compat
build/lua-compat
flags=(--edition 2021 -O -A dead_code --test --cfg native_history --cfg idle_encoding --cfg migration_test src/lib.rs)
rustc "${flags[@]}" -o build/old4
build/old4 --exact tests::lua_interop
rustc "${flags[@]}" --cfg adaptive_history -o build/old5
build/old5 --exact tests::lua_interop
rustc "${flags[@]}" --cfg block_history --cfg small_blocks --cfg fleet_packing --cfg constant_blocks --cfg game_profile -o build/migration
build/migration --include-ignored --test-threads=1
