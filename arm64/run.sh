#!/usr/bin/env bash
# Boot the MBOS ARM64 desktop in a QEMU window for manual testing.
#
#   bash arm64/run.sh            # keep the documents from the last run
#   bash arm64/run.sh --fresh    # start from an empty data disk (the whole guide again)
#   bash arm64/run.sh --thread-demo  # synthetic kitchen thread on its own disk
#   bash arm64/run.sh --theme dark --res 1920x1200 --kbd it   # any `cargo xtask run` option
#
# The default and demo disks are run-disk.img and thread-demo-disk.img (git-ignored).
# Never put real secrets or personal data in the experimental OS.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
export PATH="$HOME/.cargo/bin:/opt/local/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"

fresh=false
demo=false
args=(--res 1920x1080)
for a in "$@"; do
    case "$a" in
        --fresh) fresh=true ;;
        --thread-demo) demo=true ;;
        *) args+=("$a") ;;
    esac
done
disk="$here/run-disk.img"
guide=
if "$demo"; then
    for a in "${args[@]}"; do
        case "$a" in
            --disk|--no-disk)
                echo "--thread-demo uses its own data disk" >&2
                exit 1 ;;
        esac
    done
    disk="$here/thread-demo-disk.img"
    guide="$here/thread-demo"
    args=(--no-net "${args[@]}")
fi
# No HVF for an arm64 guest on an Intel Mac or Linux: software emulation.
[ "$(uname -sm)" = "Darwin arm64" ] || args+=(--tcg)

command -v qemu-system-aarch64 >/dev/null || { echo "qemu-system-aarch64 not found (brew install qemu, or port install qemu)" >&2; exit 1; }

stage=$(MBOS_STAGE="$here/.stage-run" MBOS_GUIDE="$guide" bash "$here/stage.sh")
if "$fresh"; then rm -f "$disk"; fi
cd "$stage"
exec cargo xtask run --release --disk "$disk" "${args[@]}"
