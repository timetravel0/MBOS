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
NET=(-nic none)
EXTRA=""
web_port() {
    PORT=${MBOS_WEB_PORT:-8080}
    [[ "$PORT" =~ ^[0-9]{1,5}$ ]] && ((10#$PORT >= 1024 && 10#$PORT <= 65535)) || { echo "Invalid web port"; exit 1; }
    NET=(-nic "user,model=virtio-net-pci,restrict=on,hostfwd=tcp:127.0.0.1:$PORT-:8080")
}
# Default: secure runtime profile with its web gateway. MBOS_SECURE=0 boots the legacy v0.3 workspace.
if [[ ${MBOS_SECURE:-1} == 1 ]]; then
    EXTRA="mbos.secure=1"
    # The runtime web gateway is a non-root broker client, reachable only from host loopback.
    if [[ ${MBOS_WEB:-1} == 1 ]]; then
        web_port; EXTRA="$EXTRA mbos.web=1"
        echo "Secure runtime profile with web gateway: https://127.0.0.1:$PORT (check the certificate fingerprint printed on the console)"
    else
        echo "Secure runtime profile: local console only, no networking"
    fi
elif [[ ${MBOS_WEB:-1} == 1 ]]; then
    web_port
    EXTRA="mbos.web=1"
    echo "Legacy workspace (not secure): http://127.0.0.1:$PORT (console token required)"
fi
exec qemu-system-x86_64 -machine q35 -cpu max -m "${MBOS_RAM:-512}" -smp 2 -nographic -no-reboot "${NET[@]}" \
    -kernel vmlinuz -initrd initramfs.cpio.gz \
    -append "console=ttyS0 rdinit=/init panic=-1 $EXTRA" \
    -drive "file=$DISK,format=raw,if=virtio"
