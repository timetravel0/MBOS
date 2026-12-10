#!/usr/bin/env bash
# Boot the MBOS ARM64 desktop in a QEMU window for manual testing.
#
#   bash arm64/run.sh            # keep the documents from the last run
#   bash arm64/run.sh --fresh    # start from an empty data disk (the whole guide again)
#   bash arm64/run.sh --theme dark --res 1920x1200 --kbd it   # any `cargo xtask run` option
#
# The data disk is arm64/run-disk.img (git-ignored). Nothing real goes in it: this is an
# experimental OS, never put real secrets or personal data here.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
export PATH="$HOME/.cargo/bin:/opt/local/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"

disk="$here/run-disk.img"
args=()
for a in "$@"; do
    if [ "$a" = "--fresh" ]; then rm -f "$disk"; else args+=("$a"); fi
done
# No HVF for an arm64 guest on an Intel Mac or Linux: software emulation.
[ "$(uname -sm)" = "Darwin arm64" ] || args+=(--tcg)

command -v qemu-system-aarch64 >/dev/null || { echo "qemu-system-aarch64 not found (brew install qemu, or port install qemu)" >&2; exit 1; }

stage=$(MBOS_STAGE="$here/.stage-run" bash "$here/stage.sh")
cd "$stage"
exec cargo xtask run --release --disk "$disk" ${args[@]+"${args[@]}"}
