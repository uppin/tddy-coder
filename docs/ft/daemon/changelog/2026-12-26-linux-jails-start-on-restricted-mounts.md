# 2026-12-26 — Linux jails start on hosts with restricted mounts, and run their programs

**Type:** Fix

- A sandboxed session no longer fails with `Operation not permitted` where a granted file is on a `nosuid`,
  `nodev` or `noexec` mount, such as `/etc/resolv.conf` on Ubuntu.
- A sandboxed program that is dynamically linked starts under the platform's read grants.
- A jail that cannot be built says which step and path failed.
- **Still open:** a Linux jail does not confine writes
  ([session liveness](../session-liveness.md), [pivot_root](../../../dev/todo/2026-06-28-tddy-sandbox-cgroups.md)).
