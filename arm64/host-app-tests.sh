#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/vibeos"
upstream=$PWD
mkdir -p target/mbos-evidence
out=$upstream/target/mbos-evidence
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
rustc --edition=2024 --test user/editor/src/lib.rs -o "$temp/editor"
"$temp/editor" 2>&1 | tee "$out/host-editor.log"
rustc --edition=2024 --test ../mbos/user/thread/src/lib.rs -o "$temp/thread"
"$temp/thread" 2>&1 | tee "$out/host-thread.log"
# The Files pure library references the actual shared formatter and UI types.
# Compile those unchanged sources, not the ARM-only system call runtime.
mkdir -p "$temp/formatter"
cat > "$temp/formatter/Cargo.toml" <<EOF
[package]
name = "vibe-app"
version = "0.1.0"
edition = "2024"
[lib]
path = "lib.rs"
EOF
printf '#![no_std]\nextern crate alloc;\n#[path="%s/libs/app/src/format.rs"]\npub mod format;\n' "$upstream" > "$temp/formatter/lib.rs"
cat > "$temp/Cargo.toml" <<EOF
[package]
name = "files-host-tests"
version = "0.1.0"
edition = "2024"
[lib]
name = "files_core"
path = "$upstream/user/files/src/lib.rs"
[dependencies]
vibe-ui = { path = "$upstream/libs/ui" }
vibe-app = { path = "formatter" }
EOF
cargo test --manifest-path "$temp/Cargo.toml" --offline --lib 2>&1 | tee "$out/host-files.log"
