# 2026-11-30 — A freshly written stub script stops failing `ETXTBSY` when a sibling test forks

**Type:** Fix (flaky test, so red)

Packages: `tddy-testing-commons` (owner of the fix), `tddy-session-lifecycle` (tests only).

## Symptom

`packages/tddy-session-lifecycle/tests/sandboxed_cursor_cli_acceptance.rs`,
`sandboxed_cursor_cli_connect_session_returns_empty_livekit`, failed once in a scoped local run on a
Linux host (6 passed, 1 failed) and passed on CI on the same code. The failure output was not kept.

## Analysis

The `ConnectSession` path under test has no race of its own. For a cursor-cli session,
`connect_session_at_session_coordinate` (`tddy-agent-launch/src/session_coordinate_handlers.rs`)
reads `.session.yaml` and returns empty coordinates. The metadata is written atomically
(`write_session_metadata_on` → `write_atomic`), so the read cannot see a torn file.
The flaky part is what comes before it: the fixture.

- `write_echo_argv_script` (and `write_echo_argv_and_subagent_env_script`) write the stub agent
  with `std::fs::write`, chmod it, and the test then has `StartSession` exec it (`agent create-chat`,
  then the agent launch).
- The seven tests in the file run in parallel threads of one process, and every one of them forks
  (git, the sandbox runner, the agent).
- `fork` copies every open fd into the child. `O_CLOEXEC` closes them only at `execve`. If thread
  B forks while thread A holds the write fd to A's stub, B's child holds a write handle to that
  inode until it execs or exits. **Linux** then fails A's `execve` with `ETXTBSY`
  ("Text file busy"). **macOS** does not, so the failure is Linux-only and load-dependent. CI
  passing proves nothing either way.
- The same race has already hit this repo twice:
  - `tddy-testing-commons/src/stub_scripts.rs` serialises the forks in its own unit tests.
  - `remote_target.rs` writes to a temp file, renames it into place and retries the exec on
    `ETXTBSY`. The rename does not close the race, because the inherited fd names the inode, not
    the path. The retry hides it, which policy forbids.
  - `docs/dev/todo/2026-11-28-x11-standin-warmup-etxtbsy-under-load.md` records a third one.

**Hypothesis:** the failing run hit `ETXTBSY` on the stub, and `StartSession` failed (`.expect("StartSession")`).
This was not confirmed from a log, because the Linux run's output is gone. On macOS it cannot
reproduce by construction.

## Fix (layer: `tddy-testing-commons`)

The test process must never hold a write fd to a script it will exec.
`StubAgentScript::build` writes the file **through a child process** (for example
`/bin/sh -c 'cat > "$1"'` with the body on stdin, then `chmod`). The write fd then exists only in
that short-lived child, and a sibling thread's fork cannot inherit it. There are no retries, no
timeouts and no locks around production spawns.

Then:

1. In `sandboxed_cursor_cli_acceptance.rs`, replace the two hand-rolled `std::fs::write` stubs with
   `a_stub_agent_script(..).with_prelude(create-chat answer).echoing_argv()…build()`.
2. In `remote_target.rs`, drop the rename and `ETXTBSY` retry in favour of the same writer.
   `StandInX11vnc::installed_in` (the todo above) also moves to it, and the todo is deleted.
3. Remove `only_one_test_at_a_time_may_fork` from the `stub_scripts.rs` unit tests. It is no longer
   needed, and keeping it would mask a regression.

**Out of scope:** other `std::fs::write` + exec fixtures elsewhere in the workspace. A
follow-up grep sweep is listed under the open questions.

## Red tests

`packages/tddy-testing-commons/tests/stub_script_fork_race.rs` (Linux-only, `#![cfg(target_os = "linux")]`):

- `an_inherited_write_fd_makes_exec_fail_with_text_file_busy` pins the mechanism
  deterministically. A child inherits the write fd, the parent closes its copy, and exec still
  fails with errno 26. Expected to **pass** (it documents the cause).
- `a_built_stub_execs_while_sibling_threads_fork`: eight hostile forker threads run while 300
  stubs are built with `a_stub_agent_script(..).build()` and each is exec'd **once**. Any
  `ETXTBSY` fails the test. Expected to **fail** against today's `std::fs::write` and pass after
  the fix.

The race runs on Linux only, so it is verified on CI or a Linux host. It compiles to nothing on
macOS.

## Open questions

- Should the fixture sweep (every `fs::write` + exec stub in other packages' tests) be part of this
  PR, or a follow-up?
- `a_built_stub_execs_while_sibling_threads_fork` is probabilistic in red. It is deterministic
  after the fix, because the race window no longer exists. Is 300 iterations × 8 forkers enough
  to fail reliably on CI's Linux runners? The first CI run will tell.
