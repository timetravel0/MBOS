#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
cargo build --locked --release
kernel=target/x86_64-unknown-none/release/mbos-native
grub-file --is-x86-multiboot2 "$kernel"
mkdir -p target/iso/boot/grub
cp "$kernel" target/iso/boot/kernel
printf 'serial --unit=0 --speed=38400\nterminal_input serial\nterminal_output serial\nset timeout=0\nset default=0\nmenuentry "MBOS Native" {\n multiboot2 /boot/kernel\n boot\n}\n' > target/iso/boot/grub/grub.cfg
grub-mkrescue -o target/mbos-native.iso target/iso
