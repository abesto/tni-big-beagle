#!/usr/bin/env bash
# Generate fixtures from the last Lua release without installing it.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p build/legacy
git archive ffc5166dce7fee2d2992b1d6ec292e0d20cde76b | tar -x -C build/legacy
python build/legacy/build.py
python tests/compat.py
python tests/compat.py --double
