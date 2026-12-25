#!/usr/bin/env bash
# Boot the MBOS ARM64 desktop in a QEMU window for manual testing.
#
#   bash arm64/run.sh            # keep the documents from the last run
#   bash arm64/run.sh --fresh    # start from an empty data disk (the whole guide again)
#   bash arm64/run.sh --thread-demo  # synthetic kitchen thread on its own disk
#   bash arm64/run.sh --se-example   # the drone of docs/QUICKSTART.md on its own disk
#   bash arm64/run.sh --help         # this text
#   bash arm64/run.sh --theme dark --res 1920x1200 --kbd fr   # any `cargo xtask run` option
#
# Needs git, rustup and QEMU 8 or later. The first time it downloads a toolchain (about 2 GB)
# and builds for some minutes; to try MBOS without building: bash quickstart.sh.
# Output: cargo's build lines, then the console of the machine; "compositor: ready" means the
# desktop is up. The disks are run-disk.img, thread-demo-disk.img and se-example-disk.img
# (git-ignored).
# Never put real secrets or personal data in the experimental OS.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
export PATH="$HOME/.cargo/bin:/opt/local/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"

fresh=false
demo=
args=(--res 1920x1080)
for a in "$@"; do
    case "$a" in
        --fresh) fresh=true ;;
        --thread-demo) demo=thread-demo ;;
        --se-example) demo=se-example ;;
        -h|--help) sed -n '2,/^set /p' "$0" | sed -e '/^set /d' -e 's/^# \{0,1\}//'; exit 0 ;;
        *) args+=("$a") ;;
    esac
done
disk="$here/run-disk.img"
guide=
if [ -n "$demo" ]; then
    for a in "${args[@]}"; do
        case "$a" in
            --disk|--no-disk)
                echo "--$demo uses its own data disk" >&2
                exit 1 ;;
        esac
    done
    disk="$here/$demo-disk.img"
    guide="$here/$demo"
    args=(--no-net "${args[@]}")
fi
# No HVF for an arm64 guest on an Intel Mac or Linux: software emulation.
[ "$(uname -sm)" = "Darwin arm64" ] || args+=(--tcg)

command -v qemu-system-aarch64 >/dev/null ||
    { echo "qemu-system-aarch64 is not installed: brew install qemu, or apt install qemu-system-arm qemu-system-gui" >&2; exit 1; }
command -v cargo >/dev/null ||
    { echo "cargo is not installed: get Rust from https://rustup.rs, or run MBOS without building: bash quickstart.sh" >&2; exit 1; }
[ -f "$here/vibeos/Cargo.toml" ] ||
    { echo "the vibeOS sources are missing: git submodule update --init arm64/vibeos" >&2; exit 1; }

stage=$(MBOS_STAGE="$here/.stage-run" MBOS_GUIDE="$guide" bash "$here/stage.sh")
if "$fresh"; then rm -f "$disk"; fi
cd "$stage"
exec cargo xtask run --release --disk "$disk" "${args[@]}"
