# 2026-12-24 — Supervisor relay: a half-closed caller socket reads as gone on macOS

**Category:** Known failure
**Source:** `fix/flaky-supervisor-and-muse-argv` — found while making the relay's hangup watcher safe

## Why it was deferred

`relay::tests::half_closing_stdin_delivers_eof_and_lets_child_finish_without_reporting_caller_gone`
fails every run under cargo on macOS, on unmodified code too (60 of 60). It passes on Linux, which is
what the supervisor runs on and what CI tests.

The cause is `poll(2)`'s hangup semantics in `watch_peer_for_hangup` (`relay.rs`). The watcher treats
`POLLHUP` as "the caller disconnected" and `POLLRDHUP`-less `POLLIN` as "the caller only half-closed
its write side":

| Peer does | Linux | macOS (measured, `socketpair`) |
|---|---|---|
| `shutdown(SHUT_WR)` only | `POLLIN` (`POLLRDHUP` when requested) | **`POLLIN` \| `POLLHUP`** |
| full `close` | `POLLIN` \| `POLLHUP` | `POLLIN` \| `POLLHUP` |

So on macOS a caller that half-closes to give the child EOF raises `POLLHUP` at once and the relay
calls `stop` on a child that is still owed its run. The Bazel build already skips the test on every
host (`unit_test_skips` in `packages/tddy-supervisor/BUILD.bazel`), so Bazel on macOS does not run it.

## What would close it

Tell a half-close from a full disconnect without relying on `POLLHUP`: on a non-Linux host, probe
with a zero-length `send` (`MSG_NOSIGNAL`) or a `recv(MSG_PEEK)` — a full disconnect fails the write
with `EPIPE`/`ECONNRESET`, a half-close does not — and fire only on that. Run it in cargo on macOS
(`cargo test -p tddy-supervisor --lib half_closing`), then drop the skip. Bringing the relay unit
tests onto Bazel on macOS needs exactly this.
