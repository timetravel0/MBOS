#!/usr/bin/env bash
# The owner's step of a release: signs dist/VERSION and makes the signed tag. Publishes nothing.
#
#   bash arm64/release/sign.sh VERSION KEY EMAIL
#   bash arm64/release/sign.sh v0.5.0-research.2 ~/.ssh/id_ed25519 owner@example.org
#
# KEY is the owner's private SSH key (ssh-keygen asks for its passphrase). Before signing it
# checks every digest, and that the files were built from the commit now checked out. Then it
# writes SHA256SUMS.sig, verifies it, makes the tag and verifies that too.
# Output: "Good" from both verifications, then the two commands that publish.
# Only the owner runs this: no script, workflow or agent holds the key.
set -euo pipefail
case "${1:-}" in -h|--help) sed -n '2,/^set /p' "$0" | sed -e '/^set /d' -e 's/^# \{0,1\}//'; exit 0 ;; esac
[ $# -eq 3 ] || { echo "usage: sign.sh VERSION KEY EMAIL (see --help)" >&2; exit 2; }
version=$1 key=$2 email=$3
root=$(cd "$(dirname "$0")/../.." && pwd)
out="$root/dist/$version"
stop() { echo "sign: $1 Nothing was signed." >&2; exit 1; }
command -v ssh-keygen >/dev/null || stop "ssh-keygen is not installed (package openssh-client)."
[ -f "$key" ] || stop "there is no key at $key."
key=$(cd "$(dirname "$key")" && pwd)/$(basename "$key")
[ -f "$key.pub" ] || stop "the public key $key.pub is missing (ssh-keygen -y -f KEY > KEY.pub makes it)."
[ -f "$out/SHA256SUMS" ] || stop "dist/$version is not there: bash arm64/release/build.sh $version"
if command -v sha256sum >/dev/null; then sum=(sha256sum); else sum=(shasum -a 256); fi
(cd "$out" && "${sum[@]}" -c SHA256SUMS >/dev/null) || stop "a file does not match SHA256SUMS: build again."
commit=$(git -C "$root" rev-parse HEAD)
grep -q "\"documentNamespace\": \".*$commit\"" "$out"/*.spdx.json ||
  stop "the files were not built from $commit, which is checked out: build again."
if git -C "$root" rev-parse -q --verify "refs/tags/$version" >/dev/null; then stop "the tag $version exists already."; fi

rm -f "$out/SHA256SUMS.sig"
ssh-keygen -Y sign -f "$key" -n mbos-release "$out/SHA256SUMS"
signers=$(mktemp); trap 'rm -f "$signers"' EXIT
echo "$email $(cut -d' ' -f1,2 "$key.pub")" > "$signers"
ssh-keygen -Y verify -f "$signers" -I "$email" -n mbos-release -s "$out/SHA256SUMS.sig" < "$out/SHA256SUMS"
# This key and OpenSSH's own program, whatever git is configured to sign with.
git=(git -C "$root" -c gpg.format=ssh -c gpg.ssh.program=ssh-keygen)
"${git[@]}" -c user.signingkey="$key" -c user.email="$email" \
  tag -s "$version" "$commit" -m "MBOS $version, research release"
"${git[@]}" -c gpg.ssh.allowedSignersFile="$signers" verify-tag "$version" || {
  git -C "$root" tag -d "$version" >/dev/null
  rm -f "$out/SHA256SUMS.sig"
  stop "the tag did not verify and was removed."
}
cat <<TXT

Signed and tagged on this computer only. To publish:

  git -C "$root" push origin $version
  (cd "$out" && gh release create $version --repo timetravel0/MBOS --prerelease --verify-tag --title "MBOS $version" --notes-file RELEASE_NOTES.md *)

To undo instead: git -C "$root" tag -d $version && rm "$out/SHA256SUMS.sig"
TXT
