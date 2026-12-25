# Making a release

A release is a commit on `master` whose ARM64 run is green ([ROADMAP](ROADMAP.md)), built twice,
walked through, and signed by the owner. No script and no agent holds the key.

## 1. Build

```sh
git clone --recurse-submodules https://github.com/timetravel0/MBOS.git && cd MBOS
bash arm64/release/build.sh v0.5.0-research.2
```

Needs git, rustup (the toolchain is pinned and installed by it) and python3. Two copies of the
commit are staged in different directories and built from nothing; the script fails unless
kernel and the three images are the same bytes. Expected: `two builds, same bytes: kernel.bin system.img demo.img example.img`,
then the digests and the commands of step 3. The files are in `dist/VERSION`.

The system image depends on the commit, the pinned vibeOS and the pinned toolchain. By default the upstream
build copies the CA bundle of the machine into the image; here it gets none, so the image
does not trust the roots of a company or a proxy that happen to be on the build machine.
An image you build with `run.sh` has your machine's roots: look at
`target/vibeos/release/roots.txt` in the staged tree, and do not hand that image to others.

What this does not show: that another processor architecture or operating system gives the same bytes. Compare the
digests on your machine with those of the release before signing.

## 2. Walk through

| Step | Expected |
|---|---|
| `cd dist/VERSION && sha256sum -c SHA256SUMS` | `OK` for each file |
| `bash boot.sh` in an empty directory with the files | a new `mbos-data.img`; the desktop with its panel; no line with `panic` on the console |
| Open **Documents** in the launcher | the Log in window, asking for the first account |
| Name, password twice, Enter | "Write down the recovery key" |
| **I have written it down** | Documents with the guide, nine documents |
| New document, text, Ctrl+S in the Editor | revision 2 in Documents |
| Close QEMU, `bash boot.sh` again, Documents | "The documents are locked until someone logs in"; after the login the document and its history |
| `bash boot.sh --demo`, Documents, first account | a second data disk, `mbos-demo-data.img`; the kitchen thread, nine documents, **Decisioni cucina** selected |
| **Ctrl+G** | sources on the left; on the right **Budget cucina**, **Ordine lavori** and **Relazione lavori** live, **Verbale riunione** and **Contratto impresa** pinned at revision 2 |
| **Budget cucina**, field `importo` to 60000, **Set** | a question that names Ordine lavori and Relazione lavori; then revision 3; Contratto impresa still pinned at revision 2 |
| `bash boot.sh --example` | the drone of the [quickstart](QUICKSTART.md); or `python3 arm64/walkthrough.py --stage STAGE --approval` for its steps by themselves |
| `MBOS_DATA=copy-of-an-older-disk.img bash boot.sh` | its documents and history |

## 3. Sign, tag and publish (the owner)

One command, on the owner's computer, with the owner's private SSH key, at the commit that was built:

```sh
bash arm64/release/sign.sh v0.5.0-research.2 ~/.ssh/YOUR_KEY YOUR_EMAIL
```

It checks the digests and that the files come from the commit checked out, signs `SHA256SUMS`, makes
the signed tag, verifies both, and publishes nothing. Expected: `Good "mbos-release" signature` and
`Good "git" signature`, then the two commands that publish (push the tag, create the prerelease) and the
one that undoes everything. The script has been run with a throwaway key on a copy of the repository;
never with the owner's.

Once, before the first signed release: add the public key to the GitHub account as a **signing key**
(Settings, SSH and GPG keys), so that it can be compared with an address that is not the release page.

After publishing, in one commit: `version`, `kernel_sha` and `system_sha` at the top of `quickstart.sh`, the version in
the README, and the digest of the demo image in the [ROADMAP](ROADMAP.md); `python3 arm64/docs-test.py` says if one
was forgotten.

## 4. How a user verifies a signed release

In the directory with the downloaded files:

```sh
shasum -a 256 -c SHA256SUMS
curl -fsSL https://api.github.com/users/timetravel0/ssh_signing_keys | sed -n 's/.*"key": "\(.*\)".*/release \1/p' > signers
ssh-keygen -Y verify -f signers -I release -n mbos-release -s SHA256SUMS.sig < SHA256SUMS
```

Expected: `OK` for each file, then `Good "mbos-release" signature`. That shows the files are the ones signed by a key
of the owner's GitHub account. It shows nothing about the quality of what is in them.
`v0.5.0-research.1` has no `SHA256SUMS.sig`: only the first command applies to it.

## Versions

- **`vX.Y.Z-research.N`** is a research prerelease. `X.Y.Z` is the milestone being worked on, not
  reached; `N` counts. It may change anything: screens, protocol, format of the journal. A disk from an earlier
  prerelease is tried before the release (last row of step 2), and what does not open is said in the notes. No
  support, no fixes to old ones.
- **`vX.Y.Z`** without a suffix will mean that the exit criteria of that milestone in the
  [ROADMAP](ROADMAP.md) have evidence. There is none yet.
- **1.0** needs what the ROADMAP says of v1.0: all ten scenarios of the Challenge Suite, the security gates, a fair
  comparison with other ways of working, signed files, and a documented trust model. In addition: a review
  by a person outside the project, and a stated promise that documents open in later versions. No date.

What changed in each version: [CHANGELOG](../CHANGELOG.md).

## Exception recorded: v0.5.0-research.1 ships unsigned

By the owner's explicit decision on 2026-12-24, the first research
prerelease, `v0.5.0-research.1`, is published **without a signature**: the
signing key is the owner's alone, no agent holds it, and the owner chose
not to delay the prerelease for it. What stands in its place is the
evidence above: the release files built twice from a clean clone of the
tagged commit with identical bytes, digests recorded in
[ROADMAP](ROADMAP.md), and `SHA256SUMS` beside the files — anyone can
rebuild and compare. That proves the files match the source; it does not
prove who published them. Signing, as in step 3, starts with the
next release; this exception does not extend to it.
