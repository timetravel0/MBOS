#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
expected=$(cat upstream.lock)
actual=$(git -C vibeos rev-parse HEAD)
test "$actual" = "$expected" || { echo "Unexpected vibeOS revision: $actual" >&2; exit 1; }
test "$(git -C vibeos rev-parse --show-toplevel)" = "$(cd vibeos && pwd)"
test -z "$(git -C vibeos status --porcelain --untracked-files=no)"
cmp LICENSE.vibeOS vibeos/LICENSE
printf 'vibeOS source verified: %s\n' "$actual"
