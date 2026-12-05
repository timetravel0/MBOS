#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
profile=${1:-probe}
if [[ "$profile" == workspace ]]; then
    default_disk=target/workspace-data.img;iso=target/mbos-workspace.iso
    display=${MBOS_NATIVE_DISPLAY:-gtk}
else
    [[ "$profile" == probe ]] || exit 1
    default_disk=target/native-data.img;iso=target/mbos-native.iso;display=none
fi
disk=${MBOS_NATIVE_DISK:-$default_disk}
if [[ ! -e "$disk" && ! -L "$disk" ]]; then
    (set -o noclobber; dd if=/dev/zero bs=1M count=1 > "$disk" 2>/dev/null)
fi
[[ -f "$disk" && ! -L "$disk" && $(stat -c %s "$disk") == 1048576 ]] || { echo "Use a dedicated 1MiB regular image" >&2; exit 1; }
[[ "$disk" != *,* ]] || { echo "Comma not allowed in disk path" >&2; exit 1; }
qmp=()
if [[ -n "${MBOS_NATIVE_QMP:-}" ]]; then qmp=(-qmp "unix:$MBOS_NATIVE_QMP,server=on,wait=off");fi
exec qemu-system-x86_64 -machine pc -vga std -cpu max -m 128 -smp 1 -nic none -display "$display" -serial stdio -monitor none -no-reboot -boot d -device isa-debug-exit,iobase=0xf4,iosize=0x04 -drive "file=$disk,format=raw,if=ide,index=0,cache=directsync" -cdrom "$iso" "${qmp[@]}"
