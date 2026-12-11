# MBOS threat model — secure runtime profile on Linux

Required by [ADR-0012](adr/0012-secure-model-native-os.md) and [SECURITY](SECURITY.md) before
hostile-workload acceptance. It defines *which* adversaries the v0.4 criteria must resist, so
that negative tests target real capabilities rather than what is already known to be blocked.
Milestone status lives only in the [ROADMAP](ROADMAP.md); this file states controls and gaps.

Update this file in the same change whenever a trust boundary, adversary capability or control
changes.

## Scope

In scope: the **secure profile** (`mbos.secure=1`, [ADR-0016](adr/0016-unified-runtime-profile.md)):
one root broker (`mbos-core … runtime-serve`, `src/runtime.rs`) owning one journal
(`/mnt/data/secure/truth.db`), an AF_UNIX socket (`/run/mbos/broker.sock`), worker processes
under UIDs 61000–61999, local clients (`mbos runtime`, `tools/secure_workspace.py`,
`tools/native_workspace.py`, `tools/mbos_runtime_mcp.py`) and the host-side import tools
(`tools/document_extract.py`, `tools/semantic_planner.py`).

Also in scope: the optional runtime web gateway (TB-8).

Out of scope: the **development profile** (CLI with `MBOS_ACTOR`, Workspace HTTP API, ModelFS).
It uses declared identities and is not a security boundary ([ADR-0018](adr/0018-single-identity-model.md)).

## Assets

| ID | Asset | Property |
|---|---|---|
| AS-1 | Journal and its history | Integrity, append-only order, provenance (`actor`) |
| AS-2 | Protected model objects and documents | Confidentiality per grant, including values reached through references |
| AS-3 | `runtime-policy` (grants) and application manifests | Integrity; only `runtime-admin` changes them |
| AS-4 | Broker | Availability, and fail-closed behaviour when unavailable |
| AS-5 | Workers and applications | Isolation from each other, from the journal and from the host |
| AS-6 | Boot bundle (kernel, initramfs, `run.sh`) | Integrity and authenticity |
| AS-7 | Proposals and approvals | An agent cannot approve its own change; approvals bind to the reviewed state |

## Trust boundaries

| ID | Boundary | Crossing |
|---|---|---|
| TB-1 | Non-root local process ↔ broker | One JSON request per connection on `/run/mbos/broker.sock` (mode 0666, directory 0755 root) |
| TB-2 | Broker ↔ storage | Root-owned 0700 directory, 0600 database and WAL/SHM files, `flock` lock |
| TB-3 | Broker ↔ worker | stdin/stdout pipes; worker under its own UID with seccomp |
| TB-4 | External document ↔ import pipeline | Host extractors (`pdftotext`, zip/XML parsing) and planner |
| TB-5 | AI agent ↔ broker | MCP bridge under the agent's own non-root UID; read, render, propose only |
| TB-6 | Build host, QEMU host ↔ guest | Kernel, modules and initramfs built on the host; `SHA256SUMS` |
| TB-7 | Administrator console ↔ broker | Root serial console; root maps to `runtime-admin` |
| TB-8 | Browser ↔ runtime web gateway | Optional (`MBOS_SECURE=1 MBOS_WEB=1`). HTTPS (rustls, TLS 1.2/1.3; self-signed certificate generated in the guest, fingerprint on the console, key root-only and read before the privilege drop) on the guest NIC, forwarded only from host `127.0.0.1` unless the LAN gate is opened (`MBOS_LAN=1`: secure profile and HTTPS required, only `MBOS_LAN_HOST` accepted as `Host`, console token disabled, user sessions only); ephemeral 256-bit token printed on the console; the gateway (`mbos SOCKET gateway ADDR 61900`) drops to UID 61900 and forwards each request to the broker as that UID |

## Adversaries

| ID | Adversary | Capabilities assumed |
|---|---|---|
| ADV-1 | Unprivileged local process: any non-root UID, including a compromised application or client | Arbitrary code as its UID; connect to the broker socket and send any bytes, at any rate; open files and devices permitted by DAC; read world-readable `/proc` entries; create sockets; spawn processes; signal processes of its own UID |
| ADV-2 | Compromised worker: code execution inside a running worker | Only the syscalls the seccomp filter allows (`read` fd 0, `write` fd 1, `exit`, `exit_group`, `rt_sigreturn`); it controls what it returns to the broker |
| ADV-3 | Malicious document | Crafted PDF, DOCX or XLSX: parser exploits, zip/XML bombs, prompt injection in text |
| ADV-4 | Misbehaving AI agent | Legitimate UID and grants through MCP; tries to read beyond grants, infer hidden data, or get its proposals applied without review |
| ADV-6 | Hostile web page or local process on the host | Make the user's browser send requests to the gateway (CSRF, DNS rebinding); connect to the forwarded port from the host |
| ADV-5 | Offline attacker with a copy of the data disk | Read and modify the disk image while MBOS is not running; restore an older copy |

**Trusted** (not defended against): root in the guest, the host and QEMU, the Linux kernel,
hardware and firmware, the build host and its packages, and other processes sharing a
client's UID (the broker identifies UIDs, not programs). Physical access equals ADV-5 plus
root.

## Threats, controls and gaps

Status: **Mitigated** (control present and covered by a negative test) · **Partial** (control
present, incomplete or untested) · **Open** (no control).

| ID | TB | ADV | Threat | Control (where) | Status | Negative test |
|---|---|---|---|---|---|---|
| T-01 | TB-1 | 1 | Impersonation: request claims another UID or `actor` | UID taken from `SO_PEERCRED` (`runtime.rs` `uid()`); request fields `uid`/`actor` ignored; journal actor = principal (ADR-0018) | Mitigated | `runtime_acceptance.py` (UID 61002 claiming 61001 and `runtime-admin` is denied) |
| T-02 | TB-2 | 1 | Read the journal directly | 0700 directory, 0600 files, umask 077 | Mitigated | `runtime_acceptance.py` (`raw_denied` for DB, WAL, SHM) |
| T-03 | TB-2 | 1 | Write or replace the journal, or plant a symlink or hard link before the broker starts | Same DAC; `check_file` refuses non-regular files, foreign owner, group/world bits, `nlink≠1`; trusted ancestor checks | Mitigated | `MBOS HOSTILE PROCESS PASS` (`tools/hostile_process.py`): read, write, rename, symlink, hard link and directory listing denied |
| T-04 | TB-1 | 1 | Read broker memory or file descriptors through `/proc` or `ptrace` | Linux: a non-root UID cannot ptrace or open `/proc/<pid>/{mem,fd}` of a root process | Mitigated | `MBOS HOSTILE PROCESS PASS` (`tools/hostile_process.py`): `ptrace`, `/proc/<pid>/mem`, `environ`, `fd` and signals denied |
| T-05 | TB-3 | 1 | Signal, ptrace or read the pipes of workers or other applications | Each worker has its own UID; no supplementary groups | Mitigated | `MBOS HOSTILE PROCESS PASS` (`tools/hostile_process.py`): `ptrace`, signal and writing to the worker's stdin denied; worker still alive |
| T-06 | — | 1 | Reach governed resources through the network | No NIC in the secure profile; legacy web not started | Partial | `MBOS HOSTILE PROCESS PASS` (`tools/hostile_process.py`): binding the broker path, deleting it, creating a socket beside it, opening an ungranted `tcp:` resource denied. Processes the broker starts cannot create sockets (seccomp; parser `socket` probe). Not mediated: local processes the broker did not start may still open network sockets |
| T-07 | — | 1 | Open block devices or other device nodes | DAC on devtmpfs nodes | Mitigated | `MBOS HOSTILE PROCESS PASS` (`tools/hostile_process.py`): `/dev/mem`, `/dev/kmem`, `/dev/port` and every block device denied; governed files and devices only through `resource-open` with a grant (`MBOS RESOURCE HANDLES PASS`): beyond-grant opens denied, read grants give read-only handles, every granted open journaled |
| T-08 | TB-1 | 1 | Denial of service: hold connections open, flood the socket, or send expensive valid requests | 2 s deadline and size limit per request; connection I/O in one thread per connection, only complete requests reach the journal thread; at most 8 in-flight connections per non-root UID and 64 overall, but a UID with nothing in flight is always admitted; root exempt; journal queue serves root first, then one request per UID in turn; catalog queries by prefix and policy cached per revision | Mitigated | `runtime_acceptance.py` `MBOS BROKER CONCURRENCY PASS` (one UID with 20 stalled connections; 9 UIDs × 8) and `MBOS BROKER LOAD PASS` (10,000 objects and grants, debug build: heaviest non-root request under 2 s; another UID and root under 1.5 s while one UID loops `list` on 8 connections). Residual: threads grow with the number of distinct UIDs; per-request CPU is bounded by model size, not by a time budget |
| T-09 | TB-1 | 1, 4 | Act after a grant is revoked | Policy checked on every request; journal re-checks writes against the policy of their time (ADR-0018); reconciliation stops applications that lost grants within about 2 s | Partial | Revocation covered by `runtime_acceptance.py`; crash during a policy update covered by `MBOS POLICY CRASH PASS` (20 SIGKILLs mid-update) |
| T-10 | TB-3 | 2 | Escape the worker or the parser | Distinct UID/GID, `no_new_privs`, default-kill seccomp (x32 ABI refused), `RLIMIT_AS/CPU/CORE`, parent-death signal | Partial | Parser: forbidden `open`, `socket` and executable memory die with SIGSYS (`MBOS PARSER SANDBOX PASS`). Fixed worker: readiness only. Code before the filter (dynamic loader, Rust start-up) is not isolated; no mount/network namespaces |
| T-11 | TB-3 | 2 | Return forged results the broker trusts | Worker output is only a checksum; the broker computes the authoritative result itself | Mitigated by design | Not applicable while workers compute nothing the broker relies on |
| T-12 | TB-4 | 3 | Exploit the parser (zip, XML, `pdftotext`) to gain code execution | Broker op `document-extract` (TXT, MD, DOCX, XLSX): Rust parser (`src/extract.rs`) in a fresh process per document under UID 61950, `no_new_privs`, `RLIMIT_AS` 256 MiB, `RLIMIT_CPU` 5 s, parent-death signal, empty environment, seccomp installed before reading input (read fd 0, write fd 1, memory without `PROT_EXEC`, exit; everything else kills); at most 2 at a time; runs in a connection thread, never the journal thread. PDF still only through the unsandboxed host tool | Partial | `MBOS PARSER SANDBOX PASS` (Linux) and `MBOS SECURE PARSER SANDBOX PASS` (guest): parsing works, runs as UID 61950, probes `open`, executable memory and `socket` die with SIGSYS. Open: PDF, and the host tool `tools/document_extract.py` still parses locally |
| T-13 | TB-4 | 3 | Zip or XML bombs, entity expansion | Sandbox parser: 1 MiB input, 32 MiB declared expanded size checked before inflating, inflate capped at the declared size, 1 MiB text, `DOCTYPE`/`ENTITY` rejected; plus the sandbox memory limit. Host tool: 8 MiB input, 32 MiB expanded | Mitigated (sandbox parser) | `extract::tests::formats_and_refusals` and `MBOS PARSER SANDBOX PASS`: lying size header, entity declaration, garbage, unsupported type rejected; broker keeps serving |
| T-14 | TB-4, TB-5 | 3, 4 | Prompt injection makes an agent propose harmful changes | Agents can only propose; approval is root-only and bound to the reviewed head and policy generation; source anchors in import plans | Partial | Approval separation tested; no injected-document fixture |
| T-15 | TB-5 | 4 | An agent approves its own proposal | `proposal-approve` and `proposal-review` require root | Mitigated | `runtime_acceptance.py` (non-root approve denied) |
| T-16 | TB-1, TB-5 | 1, 4 | Infer protected data through rendering, relations, history or errors | Render requires read on every reference; historical pins, nested values and graph queries denied to restricted clients; `history` needs read on the object and omits document text (raw templates name other objects); `proposal-mine` lists only the caller's proposals; generic error message | Partial | Render denial tested; no systematic leak test (R-026) |
| T-17 | TB-2 | 5 | Edit or truncate the journal offline | SHA-256 hash chain; `verify` at broker start | Partial | `journal_hash_chain_detects_tampering`. A full rewrite with recomputed digests is undetected without a head stored elsewhere; nothing is signed (R-024) |
| T-18 | TB-2 | 5 | Roll back to an older valid copy of the disk | None | **Open** | R-024 |
| T-19 | TB-2 | 5 | Read protected data from the disk image | None: the disk is not encrypted | **Open** | Accepted for the prototype; record before any LAN or multi-user claim |
| T-20 | TB-6 | — | Tampered boot bundle | `SHA256SUMS` checked by `run.sh` (integrity only); optional signature check `tools/verify_bundle.sh` with an independently provisioned key | Partial | No secure boot, anti-rollback or signing in CI (R-024, R-027) |
| T-21 | TB-6 | — | Compromised dependency | `Cargo.lock` with `--locked` builds | Partial | No SBOM, dependency review or signed release (R-027) |
| T-23 | TB-8 | 6 | Cross-site request or DNS rebinding drives the gateway | `Host` must be `localhost`/`127.0.0.1`; `Origin` must match; `Sec-Fetch-Site: cross-site` refused; bearer token required (not a cookie); CSP `default-src 'none'` | Partial | Token, origin and path checks in `tests/web.rs`; `MBOS WEB ABUSE PASS` sends forged `Origin`, `Sec-Fetch-Site: cross-site`, foreign `Host` and `text/plain` requests with a valid session over HTTPS: all refused; no cookie is ever set. Not driven from a real browser |
| T-24 | TB-8 | 6 | Steal or guess the token | 256-bit random token, constant-time comparison, shown only on the console; host loopback only | Partial | A host process able to read the QEMU console output gets the token: the host is trusted |
| T-25 | TB-8, TB-1 | 1, 6 | Compromised gateway acts beyond its role | The gateway is UID 61900 with no special status: the broker applies that UID's grants. It never opens the database. `runtime-services` grants only `service-observe`, read-only; a write grant on it is refused | Mitigated | `runtime_acceptance.py` `MBOS RUNTIME WEB GATEWAY PASS`: process UID 61900, denied before grant, write/reconcile/config/policy/approve/model-admin denied after grant, nothing written |
| T-26 | TB-8 | 6 | One browser identity for every person using the page | Web users are broker principals (UID 62000–62999, ADR-0019): invite code, argon2id password, broker-issued 256-bit session token (idle 30 min, absolute 8 h), logout, revocation on disable/reset; only UID 61900 may log in or present sessions; enrollment, login, logout, expiry and revocation journaled in `runtime-session-log` without tokens. The console token still acts as the gateway principal | Partial | `runtime_acceptance.py` `MBOS WEB SESSIONS PASS`. Login limits: 10 failures per account, 20 per client address in 15 minutes, checked before hashing; failures of known accounts and locks journaled (`MBOS WEB ABUSE PASS`). Residual: an attacker can lock an account or, in the VM, all host browsers for 15 minutes (`login-unblock` clears); a compromised gateway sees passwords in flight |
| T-27 | TB-8 | 6 | Read or alter browser traffic (credentials, session tokens) on the path | HTTPS with rustls; certificate pinned by the user against the console fingerprint (trust on first use); key root-only, never readable by UID 61900; plain HTTP not served when TLS is configured | Partial | `tests/web.rs` TLS test, `MBOS WEB TLS PASS`, `secure_smoke.py` fingerprint pin. Residual: a user who accepts the browser warning without checking the fingerprint can be intercepted; no certificate rotation or revocation |
| T-28 | TB-1, TB-8 | 1, 6 | One principal (or a compromised account) pushes a change through alone | Policy `approvals`: N distinct listed approvers, proposer excluded, each counted once, approvals bound to object revision and policy generation; root approves only if listed | Partial | `MBOS MULTI-AUTHORITY APPROVAL PASS`. Residual: root can write the object or rewrite the policy directly (journaled); approvals are a rule for proposals, not a limit on the administrator |
| T-29 | TB-8 | 6 | Exhaust the gateway with slow or huge requests | Thread per connection, at most 32 at once and 8 per client address (beyond: closed); TLS handshake and request each within 5 s, checked between reads; headers ≤ 16 KiB, body ≤ 64 KiB; argon2 at most 2 at once in the broker | Partial | `MBOS WEB ABUSE PASS`: 8 connections dripping a ClientHello cut within 10 s, a 9th closed at once, then normal service; oversized header and body refused. Residual: one address can hold its own 8 slots for 5–8 s at a time; in the VM all host clients share one address |
| T-30 | TB-8 | 6 | Network attacker reaches the gateway once it leaves host loopback | LAN only by explicit `MBOS_LAN=1` with `MBOS_LAN_HOST`, refused without the secure profile and its gateway; a public host requires TLS; console token disabled; only user sessions (argon2id, login limits per account and per address, T-26); `Host` restricted to loopback names and `MBOS_LAN_HOST` | Partial | `lan_gateway_requires_tls_and_accepts_only_sessions` (host), `MBOS SECURE LAN GATE PASS` (guest reached through the runner's non-loopback address: certificate names it, no token, enroll/login/logout). Residual: no defence against a LAN attacker beyond passwords and limits (no MFA, no client certificates); the user must check the fingerprint once; exposure depends on the host firewall |
| T-22 | TB-1 | 1 | Use development-profile tools (web, ModelFS, CLI) on the secure database | The secure profile does not start them; the guest `mbos` wrapper only forwards to the broker; DAC blocks non-root access to the database | Mitigated | `MBOS HOSTILE PROCESS PASS` (`tools/hostile_process.py`): `mbos DB list`, `verify` and `serve` on the secure database fail |

## Hostile-process acceptance plan (v0.4 criterion 5)

Implemented by `tools/hostile_process.py`, run by `tools/runtime_acceptance.py` as UID 61666
without grants and then with one read grant (`MBOS HOSTILE PROCESS PASS`). Every attempt must be
denied, the journal head must not change, the broker must keep serving other clients and the
attacked worker must stay alive. Most denials come from Linux itself (DAC, `ptrace` rules);
the test proves MBOS does not weaken them. It runs on the CI Linux host, not yet inside the guest:

1. T-03: open the database for writing, rename it, create a symlink or hard link in its directory.
2. T-04: `ptrace` the broker; open `/proc/<broker>/mem`, `environ` and `fd/*`.
3. T-05: signal, `ptrace` or open the `/proc` pipes of a worker owned by another UID.
4. T-06: create TCP/UDP sockets; connect and listen on loopback; use abstract Unix sockets to impersonate the broker.
5. T-07: open `/dev/vda`, `/dev/mem`, `/dev/kmem` and `/dev/port`.
6. T-08: hold many connections open and send slow or oversized requests; a legitimate request must still complete within a stated bound.
7. T-10: inside a worker, a forbidden syscall must terminate the process (done for the parser).
8. T-22: run the development CLI and web server against the secure database.

## Residual risks accepted for the prototype

Root and host are trusted. Same-UID programs are indistinguishable. The disk is not encrypted
and history can be rolled back by anyone with the disk. Denial of service is only partly bounded (per-UID connection limits). None of these may be claimed as solved without a control and a negative test
listed in this file.

## ARM64 profile (arm64-native, experimental)

On the pinned vibeOS foundation the boundaries differ; decision and controls in
[ADR-0021](adr/0021-arm64-model-service.md), evidence in the ROADMAP.

| ID | Boundary | Crossing | Control | Negative test |
|---|---|---|---|---|
| TA-1 | Any process ↔ journal file | path syscalls under `/data` | kernel refuses every path into `/data/.model` (normalised), listings hide it; only `MODEL_STORE_OPEN` with `rights::MODEL_STORE` opens it, handle not duplicable/transferable/mappable | `mbos-test first`: open/stat/create/mkdir/unlink/rename/rmdir variants refused, `MODEL_STORE_OPEN` without the right refused |
| TA-2 | Session, apps ↔ store authority | handle inheritance | only `/bin/modeld` gets `MODEL_STORE`; session root and console lack it (compile-time assertions) | upstream suite + `mbos-test` |
| TA-3 | App ↔ modeld | client channel bound by the launcher | identity from the channel, never the message; no handles accepted; principal 0 refused; generation-based revocation closes channels; per-principal and global channel quotas | forged control on a client channel, revoked channel, quota, read-only principal, unauthorized editor (`e2e --only mbos`) |
| TA-4 | modeld ↔ disk | append + sync | hash-chained frames; only an interrupted last append is dropped; damage fails closed; journal bounded (64 MiB) | damaged-journal boot, three power cuts |
| TA-5 | App ↔ whole journal (backup, restore) | `Backup`, `RestoreBackup` on a client channel | only channels bound with the `backup` grant (`apps.conf`, Documents only; with write), never handed on by `Delegate`; restore reads the file through one bounded handle and replays it completely to the chain head the user confirmed before replacing the journal, then modeld stops and init restarts it; allowed on a damaged journal (the way back); Documents asks first and backs up the current state (asks again if it cannot) | `mbos-test first`: backup and restore refused without the grant and on a delegated channel, truncated/foreign/missing backups and another head refused with nothing changed, restore then restart; `mbos-test damaged`: restore over a damaged journal; `e2e --only mbos` recovery (kill, reopen, restore) |
| TA-6 | App ↔ store, read-only viewer (Thread) | `DelegateRead` on a client channel ([ADR-0025](adr/0025-arm64-read-only-delegation.md)) | Thread reads what Documents reads; a broad channel reads everything until the durable ACL (P0); unchanged residual. The channel is unscoped on the caller's principal and grant generation with `write` and `backup` cleared, so `may()` refuses every write, type, import, restore, preview and write-restoring delegation; refused to object-scoped, governance and revoked callers; revocation and channel quotas apply as to any channel | `mbos-test first`: every write refused, reads work, cannot regain write, scoped editor cannot widen, change notices received, `thread_target_revoked` |

Open on ARM64 (ADR-0021): reply-budget exhaustion by a granted app, no per-principal quota
(the journal bound is global), principal-wide authorization, open apps not reconnected after
modeld restarts, planted journal from an unpatched kernel, backups as plain unencrypted
and unsigned files (a restore trusts the backup's records, principals included, once the user
confirms; the restore path is opened with modeld's own file access, so its answers reveal
whether a file exists), no encryption at rest.

ARM64 object channel attenuation: the trusted service stores the scope per connection, not in client requests. A delegated object channel cannot widen its scope or write right, including legacy redelegation; backup authority is stripped. List/search, notifications and graph endpoints use the same scope check. Trusted launcher bindings remain principal-wide, and revocation remains principal-wide. No persistent ACL or per-object revocation claim. Preview head and timing are possible global-state side channels; do not expose global preview digests to restricted clients.

Governed text path: only trusted control handles assign governance roles; role channels cannot direct-write or delegate. Approval requires a distinct principal, exact candidate digest and unchanged journal head, and consumes pending state. The durable frame includes proposer, approver, reason and baseline. This does not establish distinct human identities, force legacy broad writers to seek approval, or persist rejected/pending proposals. A trusted launcher must not give an AI broad write or approval authority. No untrusted external service receives control handles.
