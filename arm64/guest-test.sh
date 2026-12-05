#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
bash "$here/verify-upstream.sh"
stage=$(mktemp -d)
cleanup(){ git -C "$here/vibeos" worktree remove --force "$stage" || true; }
trap cleanup EXIT
git -C "$here/vibeos" worktree add --detach "$stage" "$(cat "$here/upstream.lock")"
mkdir -p "$stage/user/mbos-probe/src"
cp "$here/guest/Cargo.toml" "$stage/user/mbos-probe/"
cp "$here/guest/main.rs" "$stage/user/mbos-probe/src/main.rs"
cp "$here/model-core.rs" "$stage/user/mbos-probe/src/lib.rs"
cp "$here/../src/capability.rs" "$stage/user/mbos-probe/src/capability.rs"
mkdir -p "$here/vibeos/target/mbos-evidence"
log="$here/vibeos/target/mbos-evidence/mbos-guest-ipc.log"
cd "$stage"
cargo xtask run --release --tcg --headless --no-net --no-disk --gpu none --append 'run=/bin/mbos-probe' --timeout 120 2>&1 | tee "$log"
tr -d '\r' < "$log" | grep -Fx 'MBOS ARM64 IPC PASS'
! grep -F 'MBOS ARM64 IPC FAIL' "$log"
