# 2026-12-21 — A per-user socket's descriptor belongs to its user, not only its path
**Type:** Fix

On a supervised Linux host, every session start of a mapped user failed with *"no daemon socket was
handed over"*, although `/run/tddy-users/<user>/daemon.sock` was the user's, mode `0600`, in a `0700`
directory of theirs. `host_socket::prepare` binds as root and `lchown`s the **path**. On Linux,
`fstat` on the socket descriptor reports the sockfs inode, which carries the creator's fsuid (root),
and the path chown never reaches it. The daemon may not stat the path through the user's `0700`
directory, so it vets the handed descriptor with `fstat`, saw uid 0 and refused it at every start
(`radxa-cm5-io`: `stat -L /proc/<supervisor>/fd/<n>` → `uid=0`, while `ls` showed the user).

- `give_descriptor` `fchown`s the listener to the user (Linux only), after the path and before the
  directory, inside the existing no-window order. A failure removes the socket file like the other
  finish steps. macOS refuses `fchown` on a socket (`EINVAL`) and needs none.
- The daemon's vet (`tddy-daemon-kernel` `owner_socket::vet_on`) is unchanged and stays strict.
- Rejected: creating the socket under the user's fsuid (`setfsuid`). It reaches the same end state,
  but it is per-thread, reports failure only through its return value, and drops
  `CAP_DAC_OVERRIDE`/`CAP_CHOWN` on the switch, so `bind()` would need the user to write the
  directory, which is root's `0700` while the supervisor works.

Tests: `the_listeners_descriptor_belongs_to_the_socket_user_not_to_the_supervisor` (root only, red
showed descriptor uid `0` against `65534`), `giving_the_descriptor_to_another_account_needs_the_privilege_to_chown`
(unprivileged only), and the daemon-side root-only pair in `owner_socket.rs`. All Linux-only. They
were run red then green in a local `rust:1.94-bookworm` container, as root and unprivileged. On
macOS (scoped): `cargo clippy -p tddy-supervisor -p tddy-daemon-kernel --all-targets -- -D warnings`
clean. Linux CI is the authority for everything else.
