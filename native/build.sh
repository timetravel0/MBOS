#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
profile=probe
args=()
if [[ "$#" == 1 && "$1" == workspace ]]; then profile=workspace;args=(--features workspace)
elif [[ "$#" != 0 ]]; then echo "Usage: build.sh [workspace]" >&2;exit 1;fi
cargo build --locked --release "${args[@]}"
kernel=target/x86_64-unknown-none/release/mbos-native
grub-file --is-x86-multiboot2 "$kernel"
stage="target/iso-$profile"
mkdir -p "$stage/boot/grub"
cp "$kernel" "$stage/boot/kernel"
printf 'serial --unit=0 --speed=38400\nterminal_input serial\nterminal_output serial\nset gfxpayload=text\nset timeout=0\nset default=0\nmenuentry "MBOS Native" {\n multiboot2 /boot/kernel\n boot\n}\n' > "$stage/boot/grub/grub.cfg"
if [[ "$profile" == workspace ]]; then iso=target/mbos-workspace.iso;else iso=target/mbos-native.iso;fi
grub-mkrescue -o "$iso" "$stage"
