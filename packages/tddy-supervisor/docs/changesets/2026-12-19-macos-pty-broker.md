# 2026-12-19 — `pty_broker` compiles on macOS again
**Type:** Fix

`pty_broker.rs` (#1253) used Linux-only `libc` items, so `tddy-supervisor` — and everything that depends on it (`tddy-session-lifecycle`, the daemon, Tddy Desktop, `tddy-session-driver`) — failed to build on macOS. CI runs only Linux, so the break merged green.

- `msghdr.msg_controllen` and `cmsghdr.cmsg_len` take the platform's own type (`as _`): `size_t` on Linux, `socklen_t` on macOS.
- `recv_fd_over_socket` passes `MSG_CMSG_CLOEXEC` on Linux (unchanged) and `0` elsewhere, where `mark_close_on_exec` sets `FD_CLOEXEC` with `fcntl` right after receipt. A received descriptor is close-on-exec on every platform; `a_received_descriptor_is_close_on_exec` pins it.
- `tests/spawn_pty.rs` and `tests/relayed_io.rs` gate the imports only their Linux tests use, so `clippy --all-targets -D warnings` passes on macOS.

Verified on macOS (scoped): `cargo test -p tddy-supervisor --lib pty_broker` 2/2, `cargo check -p tddy-supervisor --all-targets`, `cargo clippy -p tddy-supervisor --all-targets -- -D warnings`. Linux is CI's.
