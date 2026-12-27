# 2026-12-27 — Tests hold the port they use

**Type:** Bug Fix

Tests that bound port 0, closed the listener and handed the number to a later server lost the port
in between: another process on the machine could take it, and the test then talked to a stranger or
its server failed its bind. The port is now never released before its user has it.

- `tddy-daemon`: `RunServerOptions` loses `host` and `port`; `run_server(host, port, options)` binds
  as before, and new `run_server_on(listener, options)` serves a listener the caller already bound —
  the same pair `serve_web_bundle_with_shutdown` / `serve_web_bundle_on` has. The daemon tests bind
  port 0 and call `run_server_on`; the wait for "the server accepts connections" is gone, because a
  bound listener accepts at once.
- `tddy-index-daemon`: the dual-transport tests start the binary with `--grpc 127.0.0.1:0` and read
  the "listening on <addr>" line it already announces on stderr.
- `tddy-coder`: the frame-headers test serves on a listener it bound itself; the 200 ms sleep is
  gone.
- `tddy-sandbox-runner`: the tunnel-failure test holds a socket that is bound and never listens for
  the whole test. `tddy-daemon`'s embedded-runtime test holds the configured port while the runtime
  builds.

Not changed, and why:

- **sshd, the LiveKit container, x11vnc and the sandbox egress shim** (everything using
  `pick_free_loopback_port`) take only a port number, so a port is still picked and released before
  they bind it. The short gap stays; none of them can be handed an open listener.
- **13 `tddy-daemon` test files** only write a port into a config that nothing binds.

The index daemon's `ConnectionReset`, seen once under Bazel on 2026-12-26, is closed with this: its
tests no longer pick a port. That two tests shared one is the likely cause, not a proven one.
