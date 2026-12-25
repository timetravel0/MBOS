#!/usr/bin/env bash
# Checks that arm64/vibeos is the pinned revision (arm64/upstream.lock), unchanged.
#
# usage, example: bash arm64/verify-upstream.sh
# output: "vibeOS source verified: REVISION", or what is wrong and exit status 1
set -euo pipefail
case "${1:-}" in -h|--help) sed -n '2,/^set /p' "$0" | sed -e '/^set /d' -e 's/^# \{0,1\}//'; exit 0 ;; esac
cd "$(dirname "$0")"
[ -e vibeos/Cargo.toml ] || { echo "The vibeOS sources are missing: git submodule update --init arm64/vibeos" >&2; exit 1; }
expected=$(cat upstream.lock)
actual=$(git -C vibeos rev-parse HEAD)
test "$actual" = "$expected" || { echo "arm64/vibeos is at $actual, not at the pinned $expected: git submodule update arm64/vibeos" >&2; exit 1; }
test "$(git -C vibeos rev-parse --show-toplevel)" = "$(cd vibeos && pwd)"
test -z "$(git -C vibeos status --porcelain --untracked-files=no)" || { echo "arm64/vibeos has local changes; MBOS changes go in arm64/patches" >&2; exit 1; }
cmp LICENSE.vibeOS vibeos/LICENSE
printf 'vibeOS source verified: %s\n' "$actual"
