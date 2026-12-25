#!/usr/bin/env bash
# Puts the programs of programs/programs.lock into a staged tree, each at its pinned commit.
#
# usage: bash arm64/programs.sh STAGE_DIR [LOCK_FILE]
# example: stage=$(MBOS_PROGRAMS=1 bash arm64/stage.sh)     (stage.sh calls this script)
# output: one line for each program, on standard error; exit status 1 if one is refused, and
#         then the tree is as before
#
# The core knows nothing of them: a tree staged without MBOS_PROGRAMS, a release included,
# has none. A program is taken from its commit, never from the files of this checkout: from
# this clone if the commit is here, otherwise fetched from the repository in the lock.
# It must be one package with one program, both of its own name and of no name the tree has:
# all programs are built into one directory, and a second one called modeld would take the
# place of the service. No build script, no macro crate, no crate from outside the tree.
# arm64/programs-test.py tries the refusals. The contract: docs/PROGRAMS.md.
set -euf -o pipefail
case "${1:-}" in -h|--help) sed -n '2,/^set /p' "$0" | sed -e '/^set /d' -e 's/^# \{0,1\}//'; exit 0 ;; esac
stage=${1:?usage: programs.sh STAGE_DIR}
root=$(cd "$(dirname "$0")/.." && pwd)
lock=${2:-$root/programs/programs.lock}
work=$(mktemp -d "${TMPDIR:-/tmp}/mbos-programs-XXXXXX")
list="$stage/assets/share/mbos/programs"
added="" done=false
finish() {
  if ! "$done" && [ -f "$work/Cargo.lock" ]; then
    for name in $added; do rm -rf "${stage:?}/user/$name"; done
    rm -f "$list"
    cp "$work/Cargo.lock" "$stage/Cargo.lock"
  fi
  rm -rf "$work"
}
trap finish EXIT
refuse() { echo "programs: $1: $2. Nothing was added." >&2; exit 1; }
[ -d "$stage/user" ] || refuse "$stage" "not a staged tree (arm64/stage.sh)"
stage=$(cd "$stage" && pwd -P)
list="$stage/assets/share/mbos/programs"
cp "$stage/Cargo.lock" "$work/Cargo.lock"
metadata() { (cd "$stage" && cargo metadata --offline --format-version 1); }
metadata > "$work/before.json"
mkdir -p "$stage/assets/share/mbos"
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
    git -C "$from" fetch -q --depth 1 -- "$url" "$commit" || refuse "$name" "commit $commit could not be fetched from $url"
  fi
  mkdir "$work/$name"
  git -C "$from" archive --format=tar "$commit:$path" > "$work/$name.tar" || refuse "$name" "there is no $path at $commit"
  tar -xf "$work/$name.tar" -C "$work/$name"
  [ -z "$(find "$work/$name" -type l)" ] || refuse "$name" "it has symbolic links"
  what=$(sed -n 's/^description = "\([^"|]*\)"$/\1/p' "$work/$name/Cargo.toml" | head -1)
  [ -n "$what" ] || refuse "$name" "its Cargo.toml has no description to show"
  added="$added $name"
  mv "$work/$name" "$stage/user/$name"
  echo "$name|$what" >> "$list"
  echo "programs: $name at $commit" >&2
done < "$lock"
# The workspace takes user/*; only the lock file of the disposable tree has to learn of them.
metadata > "$work/after.json" || refuse "the programs" "cargo cannot resolve them with the crates of the tree alone"
python3 - "$work/before.json" "$work/after.json" "$stage" $added <<'PY' || refuse "the programs" "see the line above"
import json, os, sys
before, after = (json.load(open(p))["packages"] for p in sys.argv[1:3])
stage, names = sys.argv[3], set(sys.argv[4:])
key = lambda p: (p["name"], p["version"], p["manifest_path"])
known, new = {key(p) for p in before}, [p for p in after if key(p) not in {key(q) for q in before}]
wrong = [f"{n}: its package has another name" for n in names - {p["name"] for p in new}]
if known - {key(p) for p in after}:
    wrong.append("a crate of the tree was replaced")
for p in new:
    n = p["name"]
    if n not in names or os.path.realpath(p["manifest_path"]) != f"{stage}/user/{n}/Cargo.toml":
        wrong.append(f"{n}: a crate from outside the tree ({p['manifest_path']})")
        continue
    bins = [t["name"] for t in p["targets"] if "bin" in t["kind"]]
    if bins != [n]:
        wrong.append(f"{n}: must build one program called {n}, not {bins}")
    for t in p["targets"]:
        if set(t["kind"]) - {"bin", "lib", "test"}:
            wrong.append(f"{n}: a target of kind {', '.join(t['kind'])} is not accepted")
print("\n".join(wrong), file=sys.stderr, end="\n" if wrong else "")
sys.exit(bool(wrong))
PY
done=true
