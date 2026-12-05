#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
exec qemu-system-x86_64 -machine q35 -cpu max -m 128 -smp 1 -nic none -display none -serial stdio -monitor none -no-reboot -device isa-debug-exit,iobase=0xf4,iosize=0x04 -boot d -cdrom target/mbos-native.iso
