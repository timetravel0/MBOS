#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
disk=${MBOS_NATIVE_DISK:-target/native-data.img}
if [[ ! -e "$disk" && ! -L "$disk" ]]; then
    (set -o noclobber; dd if=/dev/zero bs=1M count=1 > "$disk" 2>/dev/null)
fi
[[ -f "$disk" && ! -L "$disk" && $(stat -c %s "$disk") == 1048576 ]] || { echo "Use a dedicated 1MiB regular image" >&2; exit 1; }
[[ "$disk" != *,* ]] || { echo "Comma not allowed in disk path" >&2; exit 1; }
exec qemu-system-x86_64 -machine pc -cpu max -m 128 -smp 1 -nic none -display none -serial stdio -monitor none -no-reboot -boot d -device isa-debug-exit,iobase=0xf4,iosize=0x04 -drive "file=$disk,format=raw,if=ide,index=0,cache=directsync" -cdrom target/mbos-native.iso
