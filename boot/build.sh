#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
# Debian/Ubuntu x86-64 build host; no privileged mounts.
[[ $(uname -m) == x86_64 ]] || { echo "x86-64 Linux build host required"; exit 1; }
KERNEL=${MBOS_KERNEL:-$(find /boot -maxdepth 1 -name 'vmlinuz-*' -type f | sort -V | tail -1)}
[[ -r "$KERNEL" ]] || { echo "Set MBOS_KERNEL to a readable Linux kernel"; exit 1; }
cargo build --locked --release --target x86_64-unknown-linux-musl
ROOT=$(mktemp -d)
trap 'rm -rf "$ROOT"' EXIT
mkdir -p "$ROOT"/{bin,sbin,proc,sys,dev,tmp,run,mnt/data,usr/bin}
cp /bin/busybox "$ROOT/bin/busybox"
# busybox-static is required, not dynamically linked busybox.
if readelf -l "$ROOT/bin/busybox" | grep -q 'Requesting program interpreter'; then echo "Install busybox-static"; exit 1; fi
KREL=${KERNEL##*/vmlinuz-}
if [[ -d /lib/modules/$KREL ]]; then
    mkdir -p "$ROOT/lib/modules"
    MODROOT="/lib/modules/$KREL"
    mkdir -p "$ROOT$MODROOT"
    for module in virtio_pci virtio_blk ext4; do
        deps=$(modprobe --set-version "$KREL" --show-depends "$module") || { echo "Cannot resolve $module for $KREL"; exit 1; }
        while read -r action path rest; do
            [[ "$action" == insmod ]] || continue
            [[ "$path" == "$MODROOT/"* || "$path" == "/usr$MODROOT/"* ]] || { echo "Unexpected module path: $path"; exit 1; }
            rel=${path#*"/lib/modules/$KREL/"}
            dest="$ROOT$MODROOT/$rel"
            mkdir -p "$(dirname "$dest")"
            cp -L "$path" "$dest"
        done <<< "$deps"
    done
    for metadata in modules.builtin modules.builtin.modinfo modules.order; do
        [[ ! -f "$MODROOT/$metadata" ]] || cp "$MODROOT/$metadata" "$ROOT$MODROOT/"
    done
    find "$ROOT$MODROOT" -type f -name "*.ko.zst" -exec zstd -d --rm -q {} +
    find "$ROOT$MODROOT" -type f -name "*.ko.xz" -exec unxz {} +
    depmod -b "$ROOT" "$KREL"
fi
for app in ln rm mktemp modprobe sh mount umount mkdir cat echo sleep poweroff sync ls touch mdev grep printf basename; do ln -s busybox "$ROOT/bin/$app"; done
cp target/x86_64-unknown-linux-musl/release/mbos "$ROOT/bin/mbos-core"
if readelf -l "$ROOT/bin/mbos-core" | grep -q 'Requesting program interpreter'; then echo "MBOS must be statically linked"; exit 1; fi
cp boot/init "$ROOT/init"
cp boot/mbos "$ROOT/bin/mbos"
cp boot/workspace "$ROOT/bin/workspace"
chmod +x "$ROOT/init" "$ROOT/bin/mbos" "$ROOT/bin/workspace"
mkdir -p dist
cp boot/run.sh dist/run.sh
cp "$KERNEL" dist/vmlinuz
(cd "$ROOT"; find . -print0 | sort -z | cpio --null -o -H newc --owner=0:0 --quiet | gzip -n > "$OLDPWD/dist/initramfs.cpio.gz")
(cd dist; sha256sum vmlinuz initramfs.cpio.gz run.sh > SHA256SUMS)
echo "Boot bundle built in dist/"
