# 2026-11-30 — A freshly written stub script stops failing `ETXTBSY` when a sibling test forks

**Type:** Fix (flaky test)

Packages: `tddy-testing-commons` (owner of the fix), `tddy-session-lifecycle` (tests only),
`tddy-screen-sharing` (tests only).

## Symptom

`packages/tddy-session-lifecycle/tests/sandboxed_cursor_cli_acceptance.rs`,
`sandboxed_cursor_cli_connect_session_returns_empty_livekit`, failed once in a scoped local run on a
Linux host (6 passed, 1 failed) and passed on CI on the same code.

## Cause — confirmed on Linux

File descriptors are per-*process*, not per-thread: every thread of a test binary shares one fd
table, and `fork` hands the child all of them. The suite's tests run in parallel threads of one
process and every one of them forks — git, the sandbox runner's forked worker, the agent — and a
**forked worker never execs**, so a write fd open in the process at fork time stays open in that
child for the child's whole life.

The fixtures wrote their stub scripts with `std::fs::write` and the test then exec'd them. When one
test's fork landed while another test held its stub's write fd, the forked child inherited it, and
Linux answered the writer's `execve` of the stub with `ETXTBSY` ("Text file busy", errno 26) until
that child exited. macOS does not, so the failure was Linux-only and load-dependent — and CI could
never see it, because CI's Linux runners gate the sandboxed suites behind cgroup delegation.

Confirmed at the fixture layer: a deterministic test pins the mechanism (a child inherits the write
fd, the parent closes its copy, the exec still fails with errno 26), and a contract test running 300
stub builds against 8 hostile forker threads failed at **iteration 4** with `os error 26` — on a
Linux host and on CI's Linux runners alike.

The same race had hit the repo three times before, each patched in place:
`tddy-testing-commons`'s own unit tests serialised their forks with a mutex;
`remote_target.rs` renamed a fully written temp file into place and retried the exec on `ETXTBSY`
(the rename does not close the race — the inherited fd names the inode, not the path; the retry only
hid it); and a stand-in `x11vnc`'s warm-up flaked under heavy parallel load
(`docs/dev/todo/2026-11-28-x11-standin-warmup-etxtbsy-under-load.md`, now closed).

## Fix

`stub_scripts::write_executable_script` (new, in `tddy-testing-commons`) writes a script and marks
it executable **without ever holding a write fd to it in the calling process**: a short-lived
`/bin/sh -c 'cat > "$1"'` child opens the file itself and takes the body on stdin. There are no
retries, no timeouts and no locks around production spawns.

- `StubAgentScript::build` goes through it.
- `sandboxed_cursor_cli_acceptance.rs`'s two hand-rolled `std::fs::write` stubs became
  `a_stub_agent_script(..).…build()` calls.
- `remote_target::write_executable` dropped its temp file, rename and `ETXTBSY` retry for the same
  writer; its warm-up exec carries no retry — the race window no longer exists, and a retry would
  only mask a regression.
- `StandInX11vnc::installed_in` and `StandInBridge` (`tddy-screen-sharing/tests/common/mod.rs`)
  moved to it — the same write-then-exec shape in the same file — and the x11vnc warm-up TODO above
  closed with them.
- The fork-serialising mutex left the `stub_scripts.rs` unit tests: it is no longer needed, and
  keeping it would mask a regression.

`stub_script_fork_race.rs` (Linux-only) stays as the pin: the deterministic mechanism test and the
contract test that a built stub execs on the first try while sibling threads fork.

## Verification

- `cargo test -p tddy-testing-commons -- --test-threads=1`: all targets pass, unit tests included,
  without the mutex; the contract test passed 20 consecutive runs after the fix (it failed at
  iteration 4 on the first pre-fix run).
- `cargo clippy -p tddy-testing-commons -p tddy-session-lifecycle -p tddy-screen-sharing -- -D
  warnings`: clean; both dependent packages' test targets compile.
- The sandboxed acceptance suite itself cannot run on the host that confirmed the mechanism — its
  `StartSession` fails `FailedPrecondition` there ("cgroup v2 delegation unavailable … Permission
  denied") before any stub is exec'd, an environment limit, not the race.
