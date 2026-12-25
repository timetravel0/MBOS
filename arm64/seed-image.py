#!/usr/bin/env python3
"""Puts another set of starting documents into a built MBOS system image.

usage: python3 arm64/seed-image.py IN.img DOCUMENTS_DIR OUT.img

The documents an empty MBOS starts with are text files in its system image, under
share/mbos/guide. This replaces them with the files of DOCUMENTS_DIR and copies everything
else, programs included, byte for byte. Nothing is compiled.

example: python3 arm64/seed-image.py mbos-VERSION-arm64-system.img arm64/se-example example.img
output:  one line with the number of files replaced; exit status 0

Format: vibe_abi::image, written by xtask/src/userland.rs of the pinned vibeOS. Repacking the
published system image with arm64/thread-demo gives the published demo image, same bytes
(arm64/docs-test.py checks it).
"""
import pathlib
import struct
import sys

ALIGN = 4096
HEADER = struct.Struct("<8sIIQQQQ")
ENTRY = struct.Struct("<IIQQQ")
GUIDE = "share/mbos/guide/"


def up(n):
    return (n + ALIGN - 1) // ALIGN * ALIGN


def unpack(img):
    if len(img) < HEADER.size:
        raise ValueError("too short")
    magic, version, count, total, entries, names, _ = HEADER.unpack_from(img)
    if total != len(img) or entries != ALIGN or count > 10_000:
        raise ValueError("not a system image of the expected version")
    files = []
    for i in range(count):
        name, length, data, size, _ = ENTRY.unpack_from(img, entries + i * ENTRY.size)
        path = img[names + name : names + name + length].decode()
        if data + size > len(img):
            raise ValueError(f"{path}: outside the image")
        files.append((path, img[data : data + size]))
    return (magic, version), files


def pack(ident, files):
    names = b"".join(p.encode() for p, _ in files)
    names_at = ALIGN + len(files) * ENTRY.size
    at = up(names_at + len(names))
    table, body, n = b"", bytearray(), 0
    for path, data in files:
        table += ENTRY.pack(n, len(path.encode()), at + len(body), len(data), 0)
        n += len(path.encode())
        body += data + bytes(up(len(data)) - len(data))
    head = HEADER.pack(*ident, len(files), at + len(body), ALIGN, names_at, len(names))
    front = head + bytes(ALIGN - len(head)) + table + names
    return front + bytes(at - len(front)) + bytes(body)


def reseed(img, directory):
    ident, files = unpack(img)
    if pack(ident, files) != img:
        raise ValueError("this image does not repack to itself: unknown format")
    seeds = sorted(pathlib.Path(directory).glob("*.txt"), key=lambda p: p.name)
    old = [i for i, (p, _) in enumerate(files) if p.startswith(GUIDE)]
    if not seeds or not old:
        raise ValueError(f"no .txt files in {directory}" if not seeds else "no documents in the image")
    rest = [f for i, f in enumerate(files) if i not in old]
    new = [(GUIDE + p.name, p.read_bytes()) for p in seeds]
    return pack(ident, rest[: old[0]] + new + rest[old[0] :]), len(new)


def main(argv):
    if len(argv) != 4 or argv[1] in ("-h", "--help"):
        print(__doc__.strip())
        return 0 if argv[1:2] in (["-h"], ["--help"]) else 2
    try:
        out, n = reseed(pathlib.Path(argv[1]).read_bytes(), argv[2])
        pathlib.Path(argv[3]).write_bytes(out)
    except (OSError, ValueError, struct.error) as e:
        print(f"seed-image: {argv[1]}: {e}. Nothing was written.", file=sys.stderr)
        return 1
    print(f"{argv[3]}: {n} starting documents from {argv[2]}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
