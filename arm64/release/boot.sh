#!/usr/bin/env bash
# Boots a downloaded MBOS release in QEMU. Needs only qemu-system-aarch64 (8 or later).
#
#   bash boot.sh             # kernel and system beside this script; documents in ./mbos-data.img
#   bash boot.sh --demo      # the synthetic kitchen renovation; its own disk, ./mbos-demo-data.img
#   bash boot.sh --example   # a drone's requirement, parameter and documents; ./mbos-example-data.img
#   bash boot.sh --help      # this text
#
# Output: the console of the machine; a line with "compositor: ready" means the desktop is up.
# On the data disk the documents are encrypted, files in Home are NOT. The machine has no
# network. Research prototype: never put real secrets or personal data in it.
# On an ARM64 Linux computer, MBOS_KVM=1 bash boot.sh ... lets the processor run MBOS itself
# instead of emulating it; nobody has tried it yet (docs/HARDWARE.md).
# More QEMU options go last, for example: bash boot.sh --demo -display none
set -euo pipefail
case "${1:-}" in
  -h|--help) sed -n '2,/^set /p' "$0" | sed -e '/^set /d' -e 's/^# \{0,1\}//'; exit 0 ;;
esac
command -v qemu-system-aarch64 >/dev/null || { echo "qemu-system-aarch64 is not installed: brew install qemu, or apt install qemu-system-arm qemu-system-gui" >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
kernel=$(echo "$here"/mbos-*-arm64-kernel.bin)
image=system disk=mbos-data.img
if [ "${1:-}" = --demo ]; then image=demo disk=mbos-demo-data.img; shift
elif [ "${1:-}" = --example ]; then image=example disk=mbos-example-data.img; shift; fi
system=$(echo "$here"/mbos-*-arm64-"$image".img)
data=${MBOS_DATA:-$PWD/$disk}
[ -f "$kernel" ] && [ -f "$system" ] || { echo "boot.sh needs exactly one mbos-*-kernel.bin and one mbos-*-$image.img beside it, in $here: download them from the same release" >&2; exit 1; }
[ -e "$data" ] || dd if=/dev/zero of="$data" bs=1 count=0 seek=268435456 2>/dev/null   # blank: formatted at first boot
accel=(-accel tcg,thread=multi -cpu cortex-a72) gic=3
if [ "$(uname -sm)" = "Darwin arm64" ]; then accel=(-accel hvf -cpu host); fi
if [ "${MBOS_KVM:-}" = 1 ]; then
  [ "$(uname -sm)" = "Linux aarch64" ] && [ -w /dev/kvm ] || { echo "MBOS_KVM needs Linux on an ARM64 processor and permission to use /dev/kvm (sudo usermod -aG kvm \$USER, then log in again)" >&2; exit 1; }
  accel=(-accel kvm -cpu host) gic=host
fi
cat >&2 <<TXT
Open Documents (launcher, bottom left). At the first start it asks for an account (invent a
name and a password) and shows a recovery key ONCE: write it down. Without a password and
without that key the documents cannot be opened again.
TXT
data=${data//,/,,}   # QEMU separates options with commas
exec qemu-system-aarch64 -machine virt,gic-version=$gic "${accel[@]}" -smp 1 -m 512M \
  -nodefaults -no-reboot -serial stdio -monitor none -global virtio-mmio.force-legacy=false \
  -kernel "$kernel" -initrd "$system" \
  -device virtio-gpu-device,xres=1280,yres=800 -device virtio-keyboard-device \
  -device virtio-tablet-device -device virtio-rng-device \
  -drive "if=none,id=hd0,format=raw,file=$data" -device virtio-blk-device,drive=hd0 "$@"
