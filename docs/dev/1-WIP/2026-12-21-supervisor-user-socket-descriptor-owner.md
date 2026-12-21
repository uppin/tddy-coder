# Changeset: a supervised per-user socket's descriptor belongs to its user

**Date**: 2026-12-21
**Status**: 🚧 In Progress
**Type**: Bug Fix

## Affected Packages

`tddy-supervisor` (fix), `tddy-daemon-kernel` (tests only)

## Related Documentation

- [packages/tddy-supervisor/docs/host-sockets.md](../../../packages/tddy-supervisor/docs/host-sockets.md) — § Creation, § Adoption in the daemon, § What is not proven

## Summary

On a supervised Linux host every session start for a mapped user failed with *"no daemon socket was
handed over for mantas"* (`tddy-daemon-kernel` `agent_tool_sockets/bind.rs`). This happened even
though `users.yaml` mapped the user and `/run/tddy-users/mantas/daemon.sock` was owned by
`mantas`, mode `0600`, in a `mantas`-owned `0700` directory.

**Cause.** The root supervisor binds the socket, then `lchown`s the **path**. On Linux, `fstat` on a
socket descriptor reports the socket's sockfs inode, which `sock_alloc` stamps with the creator's
fsuid (root), and a path chown never changes it. The daemon (user `tddy`) may not stat the path
through the user's `0700` directory (`EACCES`), so `owner_socket::vet_on` falls back to `fstat` on
the descriptor. That reports uid 0, so the socket is refused at startup and the user has no
inherited socket.

Seen on `radxa-cm5-io` (kernel 6.1), 2026-12-21. After every restart the daemon logged `not serving
the inherited descriptor 4 as mantas's daemon socket: /run/tddy-users/mantas/daemon.sock is owned by
uid 0, not by mantas (uid 1002)`. `stat -L /proc/<supervisor>/fd/<n>` on the live listener showed
`uid=0 gid=0`, while `ls` showed the path owned by `mantas`.

## Scope

- [x] `host_socket::prepare` gives the listener's descriptor to the user (`fchown` on the socket fd,
      Linux only) after the path and before the directory, inside the existing "no window" order.
- [x] The daemon's vet is unchanged and stays strict: a descriptor that reports root is still refused.
- [x] Failing tests first.

**Rejected alternative:** creating the socket under the user's fsuid (`setfsuid`/`setfsgid`
around `socket()`+`bind()`). It ends in the same state, but `setfsuid` is per-thread and reports
failure only through its return value. Switching fsuid from 0 to the user also drops
`CAP_DAC_OVERRIDE`/`CAP_CHOWN`/`CAP_FOWNER` from the effective set, so `bind()` would need the user
to write the directory, which is root's `0700` while the supervisor works. That would mean
reordering the directory steps. `fchown` on the descriptor follows `pty_broker.rs`, which already
`fchown`s a descriptor. macOS refuses `fchown` on a socket (`EINVAL`), and nothing on macOS needs it.

## Technical Changes

**State A:** the socket path and the directory are the user's. The socket descriptor is root's.

**State B:** `host_socket.rs` adds `give_descriptor(listener, uid, gid)` (`fchown`, Linux), which
`prepare`'s `finish` step calls after `lchown(path)` and before `change_owner(directory)`. A failure
removes the socket file, as the other finish steps do. The module docs say the socket itself is
given to the user.

## Tests

| Test | Where | Runs as | Pins |
|---|---|---|---|
| `the_listeners_descriptor_belongs_to_the_socket_user_not_to_the_supervisor` | `tddy-supervisor` `host_socket.rs` | root only (Linux) | `bind_host_socket` for `nobody`: `fstat` on the listener reports nobody's uid (red: 0) |
| `giving_the_descriptor_to_another_account_needs_the_privilege_to_chown` | `tddy-supervisor` `host_socket.rs` | unprivileged only (Linux) | `give_descriptor` really `fchown`s the descriptor: the kernel's refusal is reported, naming the socket descriptor |
| `a_handed_over_socket_whose_descriptor_is_its_users_is_adopted` | `tddy-daemon-kernel` `owner_socket.rs` | root only (Linux) | the fstat fallback accepts a supervisor-shaped socket whose descriptor is the user's |
| `a_handed_over_socket_whose_descriptor_is_roots_is_refused_though_its_path_is_the_users` | `tddy-daemon-kernel` `owner_socket.rs` | root only (Linux) | the vet stays strict: a path-only chown is still refused |

The root-only tests use the repo's existing `is_root()` early-return gate
(`agent_tool_sockets_tests.rs`). CI runs unprivileged, so only the unprivileged test runs there. All
four were run on Linux in a local `rust:1.94-bookworm` container, as root and as an unprivileged
account: red before the fix (descriptor uid `0` vs `65534`; `give_descriptor` accepted a chown the
kernel must refuse), green after.

## Validation Results

- Scoped local (macOS): `./dev cargo clippy -p tddy-supervisor -p tddy-daemon-kernel --all-targets -- -D warnings` clean.
  `./test -p tddy-supervisor -p tddy-daemon-kernel`: everything passes except
  `relay::tests::half_closing_stdin_delivers_eof_and_lets_child_finish_without_reporting_caller_gone`,
  which **fails before this change too**. It fails with the base versions of both touched files,
  deterministically, on macOS and in the Linux container, and passes on master's CI. It is not
  caused by this change.
- Linux container (as root): the new supervisor and daemon-kernel tests pass. The existing tests
  that assume a non-root runner fail as root, as they do at the base.
- Linux container (unprivileged): `owner_socket` 6/6 and `host_socket` 15/15 pass.
- Not proven: the real root supervisor plus unprivileged daemon plus session start on a host.
  That needs a redeploy to `radxa-cm5-io`.
