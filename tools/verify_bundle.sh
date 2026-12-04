#!/bin/bash
# Offline release authenticity check. Trust anchor must be provisioned independently.
set -euo pipefail
[[ $# == 2 ]] || { echo "usage: bash tools/verify_bundle.sh BUNDLE TRUSTED_PUBLIC_KEY" >&2; exit 2; }
bundle=$(realpath -- "$1")
key=$(realpath -- "$2")
cd "$bundle"
openssl dgst -sha256 -verify "$key" -signature SHA256SUMS.sig SHA256SUMS
python3 - <<'PY'
import pathlib,re,hashlib
expected={"vmlinuz","initramfs.cpio.gz","run.sh"}
seen=set()
for line in pathlib.Path("SHA256SUMS").read_text(encoding="ascii").splitlines():
    m=re.fullmatch(r"([0-9a-f]{64})  (vmlinuz|initramfs\.cpio\.gz|run\.sh)",line)
    if not m or m[2] in seen: raise SystemExit("invalid signed manifest")
    p=pathlib.Path(m[2])
    if not p.is_file() or p.is_symlink(): raise SystemExit("invalid artifact")
    with p.open("rb") as src:
        if hashlib.file_digest(src,"sha256").hexdigest()!=m[1]:raise SystemExit("digest mismatch")
    seen.add(m[2])
if seen!=expected:raise SystemExit("incomplete signed manifest")
print("MBOS SIGNED BUNDLE VERIFIED")
PY
