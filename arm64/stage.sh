#!/usr/bin/env bash
# Builds the MBOS ARM64 source tree: the pinned vibeOS revision, MBOS's versioned patches
# (arm64/patches, applied in name order) and MBOS's own sources (arm64/mbos/{model,client}
# -> mbos/, arm64/mbos/user/* -> user/*, built into /bin like upstream programs,
# arm64/mbos/xtask/*.rs -> xtask/src/, MBOS acceptance phases of the host tool;
# arm64/mbos/assets/ -> assets/, files baked into the system image such as the guide).
# The tree is a disposable git worktree of the submodule; its target/ is kept between runs.
# Prints the tree's path. MBOS_STAGE overrides the location.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
stage=${MBOS_STAGE:-$here/.stage}
bash "$here/verify-upstream.sh" >&2
rev=$(cat "$here/upstream.lock")
[ -e "$stage/.git" ] || git -C "$here/vibeos" worktree add --detach "$stage" "$rev" >&2
git -C "$stage" reset -q --hard "$rev"
git -C "$stage" clean -qfdx -e target
for p in "$here"/patches/*.patch; do
  [ -e "$p" ] || continue
  if [[ "$(basename "$p")" == 0002-ipc-resource-isolation.patch ]]; then
    git -C "$stage" apply --unidiff-zero --whitespace=nowarn "$p"
  else
    git -C "$stage" apply --whitespace=nowarn "$p"
  fi
done
mkdir -p "$stage/mbos"
for lib in model client; do
  cp -RL "$here/mbos/$lib" "$stage/mbos/"
done
for app in "$here"/mbos/user/*/; do
  [ -d "$app" ] && cp -RL "${app%/}" "$stage/user/"
done
cp "$here"/mbos/xtask/*.rs "$stage/xtask/src/"
cp -R "$here"/mbos/assets/. "$stage/assets/"
echo "$stage"
