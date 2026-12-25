#!/usr/bin/env bash
# MBOS in five minutes, with a systems-engineering example. See --help or docs/QUICKSTART.md.
set -euo pipefail
version=v0.5.0-research.1
# Digests of the published release, kept here so that the download is checked against the clone.
kernel_sha=76c36216126386e4a027e1a63a5363c093d25b317c36316a19ae9ba1d42c7aa4
system_sha=4513bcb34af08bfbb249aebda4b57bf293aed527b8b464aad00470b91aeb4d00

usage() {
  cat <<'TXT'
MBOS quickstart: change an engineering parameter and see what depends on it, before saving.

usage: bash quickstart.sh [--fresh] [--from-source] [--verify] [QEMU options]

  (nothing)      download the published release once (18 MB, checked), put the example
                 documents in it and open the desktop in a QEMU window; nothing is compiled
  --fresh        forget what you did in the example and start again
  --from-source  build this checkout instead of downloading (needs Rust; see arm64/run.sh)
  --verify       say how far this computer is supported and whether it has what is needed,
                 and stop: nothing is downloaded or started
  --help         this text

The example is a drone: a requirement, a parameter it constrains, documents that follow the
parameter, one that is pinned to the agreed revision. In the desktop, in this order:

  create     Documents (bottom left), first account, WRITE DOWN the recovery key
  reference  "Battery capacity" is selected; Details lists who links to it, live or pinned
  baseline   Ctrl+H, type PDR, Enter: the exact revision of every document, under a name
  change     back in Documents: click the row  capacity_wh = "190",  type 170, press Set
  impact     before anything is saved, a question names the documents that follow
  approve    Set saves revision 3. To make changes wait for another person's approval:
             Ctrl+P on a document you have shared for editing

Every step with what you should see: docs/QUICKSTART.md. The words: docs/GLOSSARY.md.
What it cannot do: docs/LIMITS.md. To leave: close the window. Your changes are kept in
arm64/.quickstart/data.img. Research prototype: no real data in it.

example:  bash quickstart.sh --fresh
output:   a few lines about the download and the start, then the desktop's own log;
          exit status 1 and a line that starts with "quickstart:" if something is missing
TXT
}
fail() { printf 'quickstart: %s\n' "$@" >&2; exit 1; }

here=$(cd "$(dirname "$0")" && pwd)
run="$here/arm64/.quickstart"
fresh=false source=false check=false display=false
extra=()
while [ $# -gt 0 ]; do
  case "$1" in
    -h|--help) usage; exit 0 ;;
    --fresh) fresh=true ;;
    --from-source) source=true ;;
    --verify|--check) check=true ;;
    *) break ;;
  esac
  shift
done
case "${1:-}" in
  ''|-?*) ;;
  *) fail "\"$1\" is not an option. See: bash quickstart.sh --help" ;;
esac
while [ $# -gt 0 ]; do
  case "$1" in -display|-nographic|-vnc) display=true ;; esac
  extra+=("$1"); shift
done

# How far this computer is supported. The same words are in project.json; arm64/facts.py compares.
host="$(uname -s) $(uname -m)"
case "$host" in
  Linux\ *) case "$(uname -r)" in *[Mm]icrosoft*) host="$host WSL" ;; esac ;;
esac
case "$host" in
  "Linux x86_64") tier="Linux on x86-64: fully supported (every test of the project runs on it)" ;;
  "Linux aarch64") tier="Linux on ARM64: best effort (the quickstart is tested on it at each change; building and the other tests are not)" ;;
  "Darwin arm64") tier="macOS on Apple Silicon: best effort (never tried by this project; issue 26 asks for it)" ;;
  "Darwin x86_64") tier="macOS on Intel: best effort (never tried by this project)" ;;
  Linux*WSL) tier="Linux inside Windows (WSL 2): best effort (never tried by this project; the window needs WSLg)" ;;
  MINGW*|MSYS*|CYGWIN*) tier="Windows without WSL: unsupported (the scripts need a Unix shell; use WSL 2)" ;;
  *) tier="$host: unsupported (nobody has tried it)" ;;
esac
if "$check"; then echo "$tier"; else echo "quickstart: $tier" >&2; fi
case "$tier" in
  *": unsupported "*) if "$check"; then exit 1; fi ;;
esac

if "$source" && ! "$check"; then
  options=(--se-example)
  if "$fresh"; then options+=(--fresh); fi
  exec bash "$here/arm64/run.sh" "${options[@]}" ${extra[@]+"${extra[@]}"}
fi

for tool in curl python3; do
  command -v "$tool" >/dev/null || fail "\"$tool\" is not installed; it is needed to prepare the example. Install it and run this again."
done
if command -v sha256sum >/dev/null; then sha() { sha256sum "$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null; then sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
else fail "neither sha256sum nor shasum is installed: the download could not be checked."; fi
command -v qemu-system-aarch64 >/dev/null || fail \
  "QEMU for ARM64 (qemu-system-aarch64) is not installed. MBOS runs inside it." \
  "  macOS:          brew install qemu" \
  "  Debian, Ubuntu: sudo apt install qemu-system-arm qemu-system-gui" \
  "Then run this again."
major=$(qemu-system-aarch64 --version | sed -n 's/^QEMU emulator version \([0-9]*\).*/\1/p')
[ "${major:-0}" -ge 8 ] || fail "QEMU 8 or later is needed; this is $(qemu-system-aarch64 --version | head -1)."
windows=$(qemu-system-aarch64 -display help 2>&1 || true)
if ! "$display" && ! grep -Eq '^(gtk|sdl|cocoa)' <<<"$windows"; then
  fail "this QEMU cannot open a window." \
    "  Debian, Ubuntu: sudo apt install qemu-system-gui" "Then run this again."
fi
if "$check"; then
  if "$source" && ! command -v cargo >/dev/null; then
    fail "cargo is not installed; --from-source needs Rust, from https://rustup.rs. Without it: bash quickstart.sh"
  fi
  room=$(df -Pk "$here" | awk 'NR == 2 { print int($4 / 1024) }')
  [ "$room" -ge 300 ] || fail "only $room MB are free here; about 300 MB are needed."
  echo "$(qemu-system-aarch64 --version | head -1); curl, python3 and $room MB free: everything needed is here"
  exit 0
fi

mkdir -p "$run"
name="mbos-$version-arm64"
fetch() { # fetch FILE SHA256
  [ -f "$run/$1" ] && [ "$(sha "$run/$1")" = "$2" ] && return
  echo "quickstart: downloading $1" >&2
  curl -fsSL --retry 2 -o "$run/$1.part" "https://github.com/timetravel0/MBOS/releases/download/$version/$1" ||
    fail "the download of $1 failed (curl's reason is above). Check the connection and run this again; nothing else was changed."
  [ "$(sha "$run/$1.part")" = "$2" ] ||
    fail "$1 is not the file this checkout expects: its SHA-256 differs. It was not used." \
      "Run this again; if it happens twice, please open an issue."
  mv "$run/$1.part" "$run/$1"
}
fetch "$name-kernel.bin" "$kernel_sha"
fetch "$name-system.img" "$system_sha"
python3 "$here/arm64/seed-image.py" "$run/$name-system.img" "$here/arm64/se-example" "$run/$name-example.img" >&2
cp "$here/arm64/release/boot.sh" "$run/boot.sh"
if "$fresh"; then rm -f "$run/data.img"; fi
echo "quickstart: starting MBOS; the steps are in docs/QUICKSTART.md" >&2
MBOS_DATA="$run/data.img" exec bash "$run/boot.sh" --example ${extra[@]+"${extra[@]}"}
