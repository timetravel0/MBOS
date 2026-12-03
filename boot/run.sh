#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ -f dist/vmlinuz && -f dist/initramfs.cpio.gz ]] || { echo "Build or download the boot bundle into dist/"; exit 1; }
(cd dist; sha256sum -c SHA256SUMS)
DISK=${MBOS_DISK:-dist/data.img}
if [[ ! -e "$DISK" ]]; then
    # Exclusive create; never reformat an existing disk.
    (set -o noclobber; : > "$DISK")
    truncate -s 128M "$DISK"
    mkfs.ext4 -q -F "$DISK"
fi
exec qemu-system-x86_64 -machine q35 -cpu max -m 512 -smp 2 -nographic -no-reboot -nic none \
    -kernel dist/vmlinuz -initrd dist/initramfs.cpio.gz \
    -append 'console=ttyS0 rdinit=/init panic=-1' \
    -drive "file=$DISK,format=raw,if=virtio"
