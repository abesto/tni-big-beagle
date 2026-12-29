#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
bash tests/legacy.sh
bash tests/migration.sh
python tests/compat.py --verify
bash build.sh
python package.py "$@"
PROFILE=1 bash build.sh
python package.py --profile
python -m unittest discover -s tests
c++ -std=c++20 -O2 -Wall -Wextra tests/mobileos.cpp -o build/mobileos-test
build/mobileos-test
python tests/base64_vectors.py
for mode in release profile; do
    flags=()
    if [[ $mode == profile ]]; then flags+=(-DBEAGLE_PROFILE); fi
    c++ -std=c++20 -O2 "${flags[@]}" tests/godot_base64.cpp tests/save_transport.cpp -o build/base64-test
    build/base64-test
done
