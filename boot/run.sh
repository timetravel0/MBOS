#!/bin/bash
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
if [[ -f "$HERE/vmlinuz" ]]; then cd "$HERE"; else cd "$HERE/../dist"; fi
[[ -f vmlinuz && -f initramfs.cpio.gz && -f SHA256SUMS ]] || { echo "Missing boot bundle"; exit 1; }
if command -v sha256sum >/dev/null; then sha256sum -c SHA256SUMS; else shasum -a 256 -c SHA256SUMS; fi
command -v qemu-system-x86_64 >/dev/null || { echo "Install qemu-system-x86"; exit 1; }
DISK=${MBOS_DISK:-data.img}
if [[ ! -e "$DISK" ]]; then
    command -v mkfs.ext4 >/dev/null || { echo "Install e2fsprogs (mkfs.ext4)"; exit 1; }
    TMP=$(mktemp "${DISK}.partial.XXXXXX")
    trap 'rm -f -- "$TMP"' EXIT
    truncate -s 128M "$TMP"
    mkfs.ext4 -q -F "$TMP"
    ln "$TMP" "$DISK"
    rm -f -- "$TMP"
    trap - EXIT
fi
[[ -f "$DISK" && ! -L "$DISK" ]] || { echo "Data disk must be a regular file"; exit 1; }
exec qemu-system-x86_64 -machine q35 -cpu max -m "${MBOS_RAM:-512}" -smp 2 -nographic -no-reboot -nic none \
    -kernel vmlinuz -initrd initramfs.cpio.gz \
    -append 'console=ttyS0 rdinit=/init panic=-1' \
    -drive "file=$DISK,format=raw,if=virtio"
