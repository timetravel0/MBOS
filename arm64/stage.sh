#!/usr/bin/env bash
# usage: stage=$(bash arm64/stage.sh)     example: then  cd "$stage" && cargo xtask build --release
# output: the path of the tree on standard output; progress on standard error
#
# Builds the MBOS ARM64 source tree: the pinned vibeOS revision, MBOS's versioned patches
# (arm64/patches, applied in name order) and MBOS's own sources (arm64/mbos/{model,client}
# -> mbos/, arm64/mbos/user/* -> user/*, built into /bin like upstream programs,
# arm64/mbos/xtask/*.rs -> xtask/src/, MBOS acceptance phases of the host tool;
# arm64/mbos/assets/ -> assets/, files baked into the system image such as the guide).
# The tree is a disposable git worktree of the submodule; its target/ is kept between runs.
# Prints the tree's path. MBOS_STAGE overrides the location; MBOS_GUIDE selects seed files;
# MBOS_PROGRAMS=1 adds the programs from outside the core (arm64/programs.sh).
set -euo pipefail
case "${1:-}" in -h|--help) sed -n '2,/^set /p' "$0" | sed -e '/^set /d' -e 's/^# \{0,1\}//'; exit 0 ;; esac
here=$(cd "$(dirname "$0")" && pwd)
stage=${MBOS_STAGE:-$here/.stage}
case "$stage" in
  /*) ;;
  *) stage="$PWD/$stage" ;;
esac
bash "$here/verify-upstream.sh" >&2
rev=$(cat "$here/upstream.lock")
upstream="$here/vibeos"
if [ ! -e "$stage/.git" ]; then
  git -C "$upstream" worktree add --detach "$stage" "$rev" >&2
elif [ -f "$stage/.git" ] && ! git -C "$stage" rev-parse --absolute-git-dir >/dev/null 2>&1; then
  git -C "$upstream" worktree repair "$stage" >&2
fi

# Reset and clean only a linked checkout of the verified submodule.
stage=$(cd "$stage" && pwd -P)
if ! stage_root=$(git -C "$stage" rev-parse --show-toplevel) ||
   ! stage_git=$(git -C "$stage" rev-parse --absolute-git-dir) ||
   ! common_git=$(git -C "$stage" rev-parse --path-format=absolute --git-common-dir) ||
   [ "$stage_root" != "$stage" ] ||
   [ "$stage_git" = "$common_git" ] ||
   [ "$common_git" != "$(git -C "$upstream" rev-parse --absolute-git-dir)" ]; then
  printf 'Not a linked vibeOS worktree: %s\n' "$stage" >&2
  exit 1
fi

git -C "$stage" reset -q --hard "$rev"
git -C "$stage" clean -qfdx -e target
for p in "$here"/patches/*.patch; do
  [ -e "$p" ] || continue
  git -C "$stage" apply --whitespace=nowarn "$p"
done
mkdir -p "$stage/mbos"
for lib in model client; do
  cp -RL "$here/mbos/$lib" "$stage/mbos/"
done
for app in "$here"/mbos/user/*/; do
  [ -d "$app" ] && cp -RL "${app%/}" "$stage/user/"
done
cp "$here"/mbos/xtask/*.rs "$stage/xtask/src/"
if [ -n "${MBOS_GUIDE:-}" ]; then
  mkdir -p "$stage/assets/share/mbos/guide"
  cp -R "$MBOS_GUIDE/." "$stage/assets/share/mbos/guide/"
else
  cp -R "$here"/mbos/assets/. "$stage/assets/"
fi
if [ -n "${MBOS_PROGRAMS:-}" ]; then bash "$here/programs.sh" "$stage"; fi
echo "$stage"
