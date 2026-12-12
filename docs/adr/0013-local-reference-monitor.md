# ADR-0013 — First enforced Linux runtime

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.
Status: implemented candidate, CI pending.

Separate fresh protected workspace; root broker owns storage (0700 directory,
0600 files, restrictive umask, lock). AF_UNIX socket in root-owned directory,
Linux SO_PEERCRED identifies UID. Root is administrator and trusted. Policy
is a journaled object with optimistic generations. Only flat scalar data
resources supported; grant read/write per UID and ID. Write requires read;
all unknown operations denied; no raw graph/history/export/AI access. Single
serialized request per connection; revocation effective at subsequent requests.
No client claims of actor accepted. Broker is authority; last authenticated
writer UID in payload and therefore revision journal. Failed requests return
generic denial. Privileged root and host, same UID applications, denial of
service, inherited/transferred sockets, offline data already read, and physical
access remain outside current guarantee. No network listener, no integration
with legacy web/ModelFS; do not point those at secure database. No sandbox
for arbitrary apps or device/resource lifecycle yet. This is UID ACL/capability
precursor, not unforgeable transferable kernel capability handles.
Root-only reference implementation is not production deployment; future
service account separation, supervised lifecycle, per-process isolation,
audit and rate limits required. Run in disposable Linux CI/VM.
