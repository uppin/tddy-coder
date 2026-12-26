# 2026-12-26 — fix(spawn): a spawn worker that dies is reaped, reported and replaced

**Type:** Bug fix (resilience)
**Branch:** `fix/new-project-spawn-worker-exit` (base `master`)
**Packages:** `tddy-spawn`, `tddy-daemon`, `tddy-desktop`

Creating a project on Tddy Desktop failed with
`create_project: clone failed: spawn worker pid=81263 exited; request 4 not sent`, and kept failing
until the app was restarted.

## Cause

- **Trigger (environmental):** at 20:31:16 an agent session ran `pkill -f 'du -sk' -u mantasi`.
  BSD `pkill` stops reading options at the first operand, so `-u` and `mantasi` became two more `-f`
  patterns, and SIGTERM went to every process whose command line held `mantasi`: every local agent
  (exit 143), the coder ssh streams, and Desktop's spawn worker (pid 81263). launchd logged
  `exited due to SIGTERM | sent by pkill[23699]`. Desktop itself survived only because `pkill` skips
  its own ancestors.
- **Product bug:** the worker was a bare `fork` of the daemon, made once before tokio started,
  because forking a multi-threaded process can deadlock the child. Nothing watched it. On the
  worker's EOF the client logged one INFO line, closed its request table, never reaped the process
  (`ps` showed `Z <defunct>`) and never replaced it. Every later clone, tool-session spawn and child
  signal failed with `… not sent`.

## Change

- **The worker is the host binary started again by exec** (`spawn_worker/process.rs`):
  `WorkerCommand::launch` runs `<this binary> --spawn-worker --git <program> --max-log-level <level>`,
  with the worker's pipe ends dup'ed onto fds 3 (requests) and 4 (responses). Between fork and exec the
  child runs only two `dup2`s, so a worker can be started at any time from the multi-threaded daemon.
  `tddy-daemon`'s `main` and `tddy-desktop`'s `run` call `serve_if_worker_invocation()` before anything
  else. `start_spawn_worker` replaces `fork_spawn_worker`.
- **`SpawnClient` supervises a worker it started** (`SpawnClient::start`):
  - the reader thread reaps the process on EOF and logs how it ended at ERROR
    (`spawn worker pid=N was killed by SIGTERM (signal 15); the next request starts a new one`). A
    clean exit, which happens only once the client let the worker go, is logged at INFO;
  - the next request starts a new worker and is sent to it. A write refused with `EPIPE` (the worker
    died before the reader saw its pipe close) is sent once more, to a new worker;
  - requests the dead worker had already been sent fail as `abandoned` and are never re-sent;
  - when starting a new worker fails, the request fails naming both the dead worker's end and that
    failure. The next request tries again.
- **The worker's log reaches the daemon's log**: the worker process installs a logger that writes
  `WorkerLine::Log { level, target, message }` lines on the response pipe, and the client logs each
  one under its own target, prefixed `[spawn worker pid=N]`. `serve::write_line` now releases the
  pipe lock before it logs a write failure, since that log call writes to the same pipe.
- `client_over` (pipes the client did not start, used by the in-thread tests) keeps the old
  behaviour: once the worker is gone, every request fails.

## Decisions

- **Exec the host binary in a hidden mode, rather than ship a separate `tddy-spawn-worker`
  binary.** A sibling binary would need `./install`, `./release`, the desktop bundle,
  `./publish.sh` and the dev launchers. A missing sibling is not a build error but a host that
  cannot start sessions. Re-executing the running binary keeps the worker and the daemon one
  version. On Linux the worker is started from `/proc/self/exe`, so an upgrade that replaced the file
  on disk still starts the running version. On macOS it is `current_exe()`.
- **Respawn instead of a fallback.** A replaced worker uses the same path and the same isolation.
  There is no in-process `spawn_as_user` fallback (`CLAUDE.md`: no fallbacks).
- **Respawn once per request, lazily.** There is no background watchdog and no retry loop: a dead
  worker costs nothing until something needs it, and a worker that cannot be started fails the
  request that asked, with the reason.
- **In-flight requests are not retried.** A clone or a spawn the dead worker was running may have
  happened, and running it twice is worse than reporting it. Only a request that provably never
  reached a worker is re-sent: one refused with `EPIPE`, or one found the worker already closed.
- **Worker logs travel over the response pipe**, not through a logger the worker builds from the
  daemon's config. A second process opening the daemon's log file would race its rotation, and a
  Finder-launched Desktop has no stderr.
- **The test runs a real process from a test-only `[[bin]]`** (`spawn_worker_host`, the `fake_lsp`
  pattern), because SIGTERM needs a process. It is started through the same `WorkerCommand` the
  daemon uses. The test waits for the reaper's ERROR record through a condvar-backed test logger,
  with no sleeps or polling.
- **Clones in the test use the suite's fake `git` on the request's `PATH`**, not a local bare repo,
  matching `worker_concurrency_acceptance` and the no-host-git rule.
- **The `ForkedWorker` variant name of `SpawnBackendChoice` is kept**, since renaming it would ripple
  through config and docs for no behaviour change. Its doc now says what it starts.

## Tests

- `packages/tddy-spawn/tests/worker_respawn_acceptance.rs` (new):
  - `a_worker_killed_by_sigterm_is_replaced_on_the_next_request`: the reproduction. On `master`
    the second clone fails with `spawn worker pid=… exited; request 2 not sent`.
  - `a_dead_worker_is_reaped_and_reported_naming_the_signal_that_killed_it`: ERROR names
    `killed by SIGTERM`, and no zombie holds the pid.
  - `a_request_the_dead_worker_was_already_running_fails_and_is_not_sent_again`
  - `the_worker_process_logs_through_the_daemon_log`
- `bazel/acceptance/daemon-kernel.txt` lists the new target.

## Docs to update at wrap

`packages/tddy-spawn/docs/spawn-worker.md`: the intro, the § Modules row for `process.rs`, the
§ Wire protocol `log` line and the stale "fork without exec" note, § Concurrency "Worker death"
(replaced on the next request), § Close-on-exec pipes (fds 3/4, `F_DUPFD_CLOEXEC`, the worker
re-marking its fds), and § Tests.

## Checked

No local cargo or Bazel build on the operator's Mac: CI is the verifier. Formatted with the dev
shell's `rustfmt`.
