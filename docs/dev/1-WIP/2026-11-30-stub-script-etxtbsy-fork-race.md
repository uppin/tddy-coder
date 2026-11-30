# 2026-11-30 — A freshly written stub script stops failing `ETXTBSY` when a sibling test forks

**Type:** Fix (flaky test)

Packages: `tddy-testing-commons` (owner of the fix), `tddy-session-lifecycle` (tests only),
`tddy-screen-sharing` (tests only).

## Symptom

`packages/tddy-session-lifecycle/tests/sandboxed_cursor_cli_acceptance.rs`,
`sandboxed_cursor_cli_connect_session_returns_empty_livekit`, failed once in a scoped local run on a
Linux host (6 passed, 1 failed) and passed on CI on the same code. The failure output was not kept.

## Analysis — confirmed

The `ConnectSession` path under test has no race of its own. For a cursor-cli session,
`connect_session_at_session_coordinate` (`tddy-agent-launch/src/session_coordinate_handlers.rs`)
reads `.session.yaml` and returns empty coordinates. The metadata is written atomically
(`write_session_metadata_on` → `write_atomic`), so the read cannot see a torn file.
The flaky part is what comes before it: the fixture.

- `write_echo_argv_script` (and `write_echo_argv_and_subagent_env_script`) wrote the stub agent
  with `std::fs::write`, chmod it, and the test then had `StartSession` exec it (`agent create-chat`,
  then the agent launch).
- File descriptors are per-*process*, not per-thread: every thread of the test binary shares one fd
  table. The suite's tests run in parallel threads of one process, and every one of them forks
  (git, the sandbox runner's forked worker, the agent). A **forked worker never execs** — it keeps
  running its parent's image — so a write fd open in the process at fork time stays open in that
  child for the child's whole life.
- If test B's `StartSession` forks its worker while test A is mid-`fs::write` of A's stub, B's child
  inherits A's write fd, and Linux answers A's `execve` of the stub with `ETXTBSY` ("Text file busy",
  errno 26) until that worker exits. **macOS** does not, so the failure is Linux-only and
  load-dependent. CI passing proves nothing either way: CI's Linux runners gate the sandboxed suites
  behind cgroup delegation and skip them.
- The same race has already hit this repo twice:
  - `tddy-testing-commons/src/stub_scripts.rs` serialised the forks in its own unit tests with a
    mutex.
  - `remote_target.rs` wrote to a temp file, renamed it into place and retried the exec on
    `ETXTBSY`. The rename does not close the race, because the inherited fd names the inode, not
    the path. The retry hides it, which policy forbids.
  - `docs/dev/todo/2026-11-28-x11-standin-warmup-etxtbsy-under-load.md` recorded a third one.

**Confirmed on a Linux host**, at the fixture layer where the fix lives:

- `an_inherited_write_fd_makes_exec_fail_with_text_file_busy` (deterministic: a child inherits the
  write fd, the parent closes its copy, the exec still fails) passes — the mechanism is exactly
  errno 26.
- `a_built_stub_execs_while_sibling_threads_fork` failed against the old `std::fs::write` at
  **iteration 4 of 300** with `Text file busy (os error 26)` under 8 hostile forker threads, on this
  host and on CI's Linux runners (PR #1092's first `Rust tests` run, shard 3/3).
- The failing acceptance test itself could **not** be reproduced in situ on this host: its
  `StartSession` fails `FailedPrecondition` on every run here — "cgroup v2 delegation unavailable …
  Permission denied" — before any stub is exec'd. That is this host's environment (the original
  flake came from a host with a delegated subtree), not the race. The in-situ confirmation therefore
  rests on the fixture-layer tests above, which exercise the exact mechanism the suite's stubs died
  of.

## Fix (layer: `tddy-testing-commons`)

The test process must never hold a write fd to a script it will exec.
`stub_scripts::write_executable_script` (new) writes the file **through a child process**
(`/bin/sh -c 'cat > "$1"'` with the body on stdin, then `chmod`). The write fd exists only in that
short-lived child, which opens the file itself, and a sibling thread's fork cannot inherit it.
There are no retries, no timeouts and no locks around production spawns.

Then:

1. `StubAgentScript::build` goes through it.
2. In `sandboxed_cursor_cli_acceptance.rs`, the two hand-rolled `std::fs::write` stubs became
   `a_stub_agent_script(..).with_prelude(create-chat answer).echoing_argv()…build()`.
3. In `remote_target.rs`, `write_executable` dropped the temp file, the rename and the `ETXTBSY`
   retry in favour of the same writer; its warm-up exec has no retry — the race window no longer
   exists, and a retry would only mask a regression.
4. `StandInX11vnc::installed_in` and `StandInBridge` (`tddy-screen-sharing/tests/common/mod.rs`)
   moved to it too — the same write-then-exec shape in the same file — and
   `docs/dev/todo/2026-11-28-x11-standin-warmup-etxtbsy-under-load.md` is closed: the stand-ins can
   no longer hold a write fd this process's forks can inherit, which was the only holder that
   explanation could not name.
5. `only_one_test_at_a_time_may_fork` is gone from the `stub_scripts.rs` unit tests. It is no
   longer needed, and keeping it would mask a regression.

**Out of scope:** the wider sweep of `std::fs::write` + exec fixtures elsewhere in the workspace —
a follow-up grep sweep.

## Verification (Linux host)

- `cargo test -p tddy-testing-commons -- --test-threads=1`: all targets pass, including both
  `stub_script_fork_race` tests and the `stub_scripts` unit tests **without** the fork-serialising
  mutex.
- `a_built_stub_execs_while_sibling_threads_fork` run 20 consecutive times after the fix: green
  every time (it failed at iteration 4 on the first pre-fix run).
- `tddy-session-lifecycle` and `tddy-screen-sharing` test targets compile; the sandboxed acceptance
  suite itself cannot run on this host (cgroup delegation, above) and is left to CI.

## Open questions — resolved

- The fixture sweep stays a follow-up; only the fixtures in the packages this PR touches moved.
- 300 iterations × 8 forkers was decisive: the pre-fix build failed at iteration 4 on both this
  host and CI's Linux runners, and the post-fix build is deterministic — the race window no longer
  exists.
