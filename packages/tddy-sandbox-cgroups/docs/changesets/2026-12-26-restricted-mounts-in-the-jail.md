# 2026-12-26 — A jail starts where a granted read is on a restricted mount

**Type:** Bug fix

The read-only remount keeps the `ro`, `nosuid`, `nodev` and `noexec` of the host mount behind each bind, read
before the jail is built; the kernel locks them in a user namespace and refused a remount that dropped one
(`EPERM`, for example on an `/etc/resolv.conf` linking into `/run`). A read granted `exec` on a `noexec` host
mount is mounted, and executing from it is refused. A failed spawn names the step and path that failed.
`tests/bind_mount_acceptance.rs` (`cgroups`) pins it.

Cross-package entry: [the Linux jail suites run](../../../../docs/dev/changesets/2026-12-26-linux-jail-suites-run.md).
