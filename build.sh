#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
sdk=${SDK:-"$PWD/.sdk"}
kit=${KIT:-"$PWD/.kit"}
mkdir -p build
if [[ ! -d "$sdk" ]]; then
  git clone --depth 1 -b v0.53 https://github.com/libriscv/godot-sandbox.git "$sdk"
fi
if [[ ! -d "$kit" ]]; then
  git clone https://github.com/treefarmer741/Tower-Networking-Inc-modding-kit.git "$kit"
  git -C "$kit" checkout 1b7055b62d9ece11643ee70d6d1d181c13be6a40
fi
if [[ ! -f "$sdk/generated_api.hpp" ]]; then
  curl -fL https://github.com/libriscv/godot-sandbox-programs/releases/download/v0.1/generated_api.hpp -o "$sdk/generated_api.hpp"
fi
echo "b4e0a6f7d951468e9c7f21769864921150a08599a4f19709c30296dfe491655c  $sdk/generated_api.hpp" | sha256sum -c -
api="$sdk/program/cpp/docker/api"
objdir=build
if [[ ${PROFILE:-0} == 1 ]]; then
  objdir=build/profile-sdk
  mkdir -p "$objdir"
fi
export api objdir
compile() {
  local extra=()
  if [[ $objdir != build ]]; then extra=(-include profile_ecalls.hpp); fi
  riscv64-linux-gnu-g++-14 "${extra[@]}" -std=gnu++23 -O3 -march=rv64gc_zba_zbb_zbs_zbc -mabi=lp64d -DVERSION=11 -fno-stack-protector -fno-threadsafe-statics -I"$api" -c "$@"
}
export -f compile
printf '%s\0' "$api"/*.cpp | xargs -0 -P 6 -n1 bash -c 'out="$objdir/$(basename "$1" .cpp).o"; [[ "$out" -nt "$1" && "$out" -nt profile_ecalls.hpp && "$out" -nt build.sh ]] || compile "$1" -o "$out"' _
[[ ${1:-} != sdk ]] || exit 0
if [[ ${1:-} != link ]]; then bash rust.sh; fi
variant=binary
if [[ ${PROFILE:-0} == 1 ]]; then variant=profile; fi
objects=()
# Only link the SDK translation units compiled above. Host benchmarks also write .o files.
for source in "$api"/*.cpp; do
  objects+=("$objdir/$(basename "$source" .cpp).o")
done
flags=(-DBEAGLE_BINARY)
if [[ $variant == profile ]]; then flags+=(-DBEAGLE_PROFILE); fi
adapter=build/adapter-$variant.obj
for dep in profile_ecalls.hpp build.sh entry.cpp mobileos.hpp native.hpp godot_base64.hpp transport.hpp profile.hpp; do
  if [[ ! "$adapter" -nt "$dep" ]]; then
    compile "${flags[@]}" -O2 -ffunction-sections -fdata-sections -I"$sdk" -I"$kit/include/tni" entry.cpp -o "$adapter"
    break
  fi
done
out=build/$variant.elf
riscv64-linux-gnu-g++-14 -static "${objects[@]}" "$adapter" build/libbeagle-$variant.a -Wl,--gc-sections -Wl,--wrap=memcpy,--wrap=memset,--wrap=memcmp,--wrap=memmove,--wrap=strlen,--wrap=strcmp,--wrap=strncmp,--wrap=malloc,--wrap=calloc,--wrap=realloc,--wrap=free -o "$out"
riscv64-linux-gnu-readelf -h "$out" | grep -E 'Machine|Flags|Type'
riscv64-linux-gnu-nm "$out" | grep ' T beagle_'
