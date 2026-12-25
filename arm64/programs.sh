#!/usr/bin/env bash
# Puts the programs of programs/programs.lock into a staged tree, each at its pinned commit.
#
# usage: bash arm64/programs.sh STAGE_DIR
# example: stage=$(MBOS_PROGRAMS=1 bash arm64/stage.sh)     (stage.sh calls this script)
# output: one line for each program, on standard error; exit status 1 if one is refused
#
# The core knows nothing of them: a tree staged without MBOS_PROGRAMS, a release included,
# has none. A program is taken from its commit, never from the files of this checkout: from
# this clone if the commit is here, otherwise fetched from the repository in the lock. It
# must have a new name and use nothing but the crates of the tree. The contract it is written
# against is docs/PROGRAMS.md.
set -euo pipefail
case "${1:-}" in -h|--help) sed -n '2,/^set /p' "$0" | sed -e '/^set /d' -e 's/^# \{0,1\}//'; exit 0 ;; esac
stage=${1:?usage: programs.sh STAGE_DIR}
root=$(cd "$(dirname "$0")/.." && pwd)
refuse() { echo "programs: $1: $2. It was not added." >&2; exit 1; }
[ -d "$stage/user" ] || refuse "$stage" "not a staged tree (arm64/stage.sh)"
work=$(mktemp -d "${TMPDIR:-/tmp}/mbos-programs-XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$stage/assets/share/mbos"
list="$stage/assets/share/mbos/programs"
: > "$list"
while IFS='|' read -r name url commit path; do
  name=$(echo $name) url=$(echo $url) commit=$(echo $commit) path=$(echo $path)
  case "$name" in ''|'#'*) continue ;; esac
  [[ "$name" =~ ^[a-z][a-z0-9-]{0,31}$ ]] || refuse "$name" "the name must be small letters, digits and hyphens"
  [[ "$commit" =~ ^[0-9a-f]{40}$ ]] || refuse "$name" "the lock must name a full commit, not \"$commit\""
  [ ! -e "$stage/user/$name" ] || refuse "$name" "MBOS already has a program of that name"
  from="$root"
  if ! git -C "$root" cat-file -e "$commit^{commit}" 2>/dev/null; then
    from="$work/$name.git"
    git init -q --bare "$from"
    git -C "$from" fetch -q --depth 1 "$url" "$commit" || refuse "$name" "commit $commit could not be fetched from $url"
  fi
  mkdir "$work/$name"
  git -C "$from" archive "$commit:$path" | tar -x -C "$work/$name" || refuse "$name" "there is no $path at $commit"
  grep -q "^name = \"$name\"$" "$work/$name/Cargo.toml" || refuse "$name" "its Cargo.toml has another name"
  what=$(sed -n 's/^description = "\([^"|]*\)"$/\1/p' "$work/$name/Cargo.toml" | head -1)
  [ -n "$what" ] || refuse "$name" "its Cargo.toml has no description to show"
  mv "$work/$name" "$stage/user/$name"
  echo "$name|$what" >> "$list"
  echo "programs: $name at $commit" >&2
done < "$root/programs/programs.lock"
# The workspace takes user/*; only the lock file of the disposable tree has to learn of them.
# Offline: a program that needs a crate from outside the tree stops here.
(cd "$stage" && cargo metadata --offline --format-version 1 >/dev/null) ||
  refuse "the programs" "cargo cannot resolve them with the crates of the tree alone"
