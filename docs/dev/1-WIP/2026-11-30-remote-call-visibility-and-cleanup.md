# Changeset: a running remote call is visible, and a dead start stops it on the target

**Date**: 2026-11-30
**Status**: 🚧 In Progress — contract + failing tests committed; green pending
**Type**: Bug Fix
**Work item**: n19 (queue `01a20f10-4a30-7df1-8c63-d12aec760d68`) — PR A of the remote-clone credential hang
**Stacked above it**: n20 (PR B, fail fast on an auth prompt). **Do not** add an auth-prompt classifier,
`ExecRequest::fail_on_auth_prompt`, `RemoteShellError::NeedsAuthentication` or `error_kind` here.

## Affected Packages

`tddy-service` (proto), `tddy-remote-shell`, `tddy-session-files`, `tddy-agent-launch`,
`tddy-tool-engine`; generated TS in `tddy-client-web`, `tddy-rust-typescript-tests`.

## Related Feature Documentation

- [PRD-2026-11-30-remote-call-visibility.md](../../ft/daemon/1-WIP/PRD-2026-11-30-remote-call-visibility.md)
- [docs/ft/daemon/session-agent-roster.md](../../ft/daemon/session-agent-roster.md) § A start has a deadline

## Summary

A start on a Coder workspace whose `GIT_ASKPASS` is `coder gitaskpass` hung in its clone: the
askpass printed *"Open the following URL to authenticate with Git: …/external-auth/github"* and
blocked. Three defects made that invisible and leaky:

1. **Visibility.** `remote_calls` lists only *finished* calls — `RecordedShell::exec`
   (`packages/tddy-remote-shell/src/recorded.rs:96`) tells its sink only when the call ends. The
   clone never ended, so the start record never named it, nor the URL it printed.
2. **The dead start says too little.** `deadline_exceeded`
   (`packages/tddy-agent-launch/src/start_deadline.rs:185`) names the step ("worktree") and nothing
   about what that step was waiting on.
3. **Leak.** Dropping a `CoderShell::exec` kills only the local `coder ssh` (`kill_on_drop`,
   `packages/tddy-remote-shell/src/coder.rs:214`). The command runs on the workspace as its own
   process group under a watchdog (`bounded`, `packages/tddy-remote-shell/src/coder/one_shot.rs:105`)
   that fires only at the request's deadline — 4 h for a clone. A cancelled or timed-out start leaves
   the clone running for hours. And a caller's `CancelTask` does not even drop the start: the
   worktree step never looks at its cancel token, so the start runs on until the 600 s deadline.

## State A → State B

| | A (today) | B (this changeset) |
|---|---|---|
| A remote call while it runs | nothing is said | `remote_call_activity{call_id, started{host,command}}`, then one `stderr_line` per line |
| Its end | `remote_call{…}` | `remote_call{…, call_id}` — the same id |
| `GetSessionStart` record | `remote_calls` (ended only) | + `in_flight_remote_calls[{call_id, host, command, last_stderr}]` |
| Deadline message | `…within 600s; it was on its worktree step` | `…; it was on its worktree step; \`<command>\` on <host> was still running, last saying: <line>` |
| Dropped Coder one-shot | local `coder` killed; remote group lives to its deadline | remote group `TERM`, then `KILL` after 2 s |
| Caller cancel of a start that ignores its token | waits for the 600 s deadline | dropped after `START_CANCEL_GRACE`, ends `CANCELLED` |

## Contract already committed (do not redesign)

- **Proto** `packages/tddy-service/proto/session.proto`: `StartSessionEvent.remote_call_activity = 9`,
  messages `StartRemoteCallActivity{call_id, oneof activity{started, stderr_line}}` and
  `StartRemoteCallStarted{host, command}`; `StartRemoteCall.call_id = 7`. TS regenerated.
- **`tddy-remote-shell`** (`src/lib.rs`, `src/recorded.rs`):
  - `trait ExecObserver { fn stderr_line(&self, line: &str); }`
  - `RemoteShell::exec_observed(&self, request, observer: &dyn ExecObserver)` — default calls `exec`
    and tells nothing.
  - `RemoteCallId(pub u64)`, `RemoteCallStart{id, address, command}`, `RemoteCallReport.id`.
  - `RemoteCallSink::started` / `RemoteCallSink::output(id, line)` — default no-ops.
  - Test double: `InMemoryShell::complains_then_hangs(command, stderr)` (fully implemented, incl.
    its `exec_observed` override).
- **`tddy-tool-engine`**: `InFlightRemoteCall{call_id, host, command, last_stderr}` and
  `StartLedgerRecord.in_flight_remote_calls` (`#[serde(default)]`).
- `ProgressCalls::report` already passes `call_id: call.id.0`.

## Green steps (in order; each ends with its scoped test command)

Every new line of stderr anywhere is **scrubbed** with `tddy_remote_shell::scrub_credentials` and cut
with `redact::tail(.., STDERR_TAIL_CHARS)` before it leaves the crate that produced it.

### 1. `RecordedShell` allocates ids and tells start/output — `packages/tddy-remote-shell/src/recorded.rs`

1. Add `static NEXT_CALL_ID: AtomicU64 = AtomicU64::new(1);` and
   `fn next_call_id() -> RemoteCallId { RemoteCallId(NEXT_CALL_ID.fetch_add(1, Ordering::Relaxed)) }`.
2. Add a private `struct ToSink<'a> { sink: &'a dyn RemoteCallSink, id: RemoteCallId, also: Option<&'a dyn ExecObserver> }`
   implementing `ExecObserver`: `stderr_line` → `sink.output(id, tail(&scrub_credentials(line.trim_end()), STDERR_TAIL_CHARS))`,
   then forwards the raw line to `also` when set.
3. Replace the body of `exec` (line 96) by a call to a new private
   `async fn run(&self, request, also: Option<&dyn ExecObserver>)` that:
   - `let id = next_call_id();` → `self.sink.started(RemoteCallStart{ id, address: self.inner.address(), command: command.clone() })`
     **before** calling the inner shell;
   - calls `self.inner.exec_observed(request, &ToSink{..})` instead of `self.inner.exec(request)`;
   - keeps the existing outcome/stderr_tail match unchanged;
   - reports with `id` (remove the `FIXME(n19 green)` and `RemoteCallId(0)` at line 125).
4. Override `exec_observed` in `impl RemoteShell for RecordedShell` → `self.run(request, Some(observer))`;
   `exec` → `self.run(request, None)`.

`cargo test -p tddy-remote-shell --test recorded_shell` → all 6 pass.

### 2. `CoderShell` tells its stderr lines — `packages/tddy-remote-shell/src/coder.rs:386`, `coder/one_shot.rs:129`

1. Move the body of `CoderShell::exec` into `exec_observed(request, observer)`; `exec` becomes
   `self.exec_observed(request, &NoObserver).await` with a private unit `NoObserver` (tells nothing).
2. Give `read_noting_the_marker` (one_shot.rs:129) a third parameter `observer: &dyn ExecObserver`.
   Keep the byte accumulation exactly as is (the final output must not change). Additionally keep a
   `line: Vec<u8>` buffer: for every byte of each chunk, on `\n` take the buffer, strip one trailing
   `\r`, and unless it equals `START_MARKER` (or the pgid line of step 3), call
   `observer.stderr_line(&String::from_utf8_lossy(..))`. A partial last line is told at EOF if non-empty.
   Pass the observer for **both** streams (coder's pty merges stderr into stdout). Lines on stdout
   are therefore told too — that is intended for a pty transport; document it on the method.

`cargo test -p tddy-remote-shell --test coder_shell_acceptance a_one_shot_tells_its_stderr_lines_while_it_is_still_running`

### 3. A dropped Coder one-shot stops its remote group — `coder/one_shot.rs:105`, `coder.rs:386`

1. In `bounded` (one_shot.rs:105) add a parameter `pgid_file: &str`. Right after
   `tddy_command=$!;` insert `printf '%s' "$tddy_command" > {pgid_file} 2>/dev/null;` and before the
   final `exit $tddy_status` insert `rm -f {pgid_file};`. `pgid_file` is shell-quoted with
   `crate::shell_single_quote`. Thread it through `one_shot_command` (one_shot.rs:63).
2. The file name: `format!("/tmp/tddy-coder-shell.{}.{}.pgid", std::process::id(), n)` where `n` comes
   from a module `static AtomicU64` counter. (No new dependency — no `uuid`.)
3. In `exec_observed`, after spawning the child, create a guard
   `RemoteGroupGuard { shell: self.clone(), pgid_file, armed: true }`. Set `armed = false` only when
   the `work` future completed (`finished.is_ok()`), i.e. the command ended on its own. Leave it armed
   on `TimedOut` too (harmless; the watchdog may be late).
4. `impl Drop for RemoteGroupGuard`: when `armed`, build
   `self.shell.command(&stop)` (coder.rs:214) with
   `stop = format!("f={q}; [ -s \"$f\" ] && g=$(cat \"$f\") && kill -s TERM -- -$g 2>/dev/null; sleep {KILL_GRACE_SECONDS}; [ -n \"$g\" ] && kill -s KILL -- -$g 2>/dev/null; rm -f \"$f\"", q = shell_single_quote(&pgid_file))`,
   call `.kill_on_drop(false)` on it, spawn it with `tokio::process::Command::spawn` and, when
   `tokio::runtime::Handle::try_current()` is `Ok`, `handle.spawn(async move { let _ = child.wait().await; })`
   so it is reaped. Spawn errors are `log::warn!`ed, never panicked on. Never block in `drop`.
   Use `-s TERM --` (dash rejects `kill -TERM -- -pgid`, see the `bounded` doc comment).

`cargo test -p tddy-remote-shell --test coder_shell_acceptance` → all pass, incl.
`a_one_shot_dropped_before_it_ends_is_stopped_on_the_workspace_too`.

### 4. Local and ssh tell stderr lines too — `packages/tddy-remote-shell/src/child.rs:62`

1. `run_to_end` gains `observer: &dyn ExecObserver`; its `stderr_fut` (child.rs:86) reads in chunks
   and tells whole lines exactly like step 2.2 (no marker filtering), still returning all bytes.
2. `LocalShell` (local.rs:60) and `SshShell` (ssh.rs:88): move `exec` into `exec_observed`, `exec`
   delegates with a no-op observer (same `NoObserver`, make it `pub(crate)` in `lib.rs`).
   SSH remote-group cleanup is **not** in scope (see TODO below).

`cargo test -p tddy-remote-shell` → green.

### 5. The progress sink carries activity — `packages/tddy-session-files/src/attachment_progress.rs:121`

Add, next to `remote_call`:
`pub fn remote_call_activity(&self, activity: tddy_service::proto::session::StartRemoteCallActivity)` —
same shape as `remote_call`, sending `StartSessionEventKind::RemoteCallActivity(activity)`.

### 6. `ProgressCalls` reports start/output — `packages/tddy-agent-launch/src/cli_session_worktree.rs:324`

In `impl RemoteCallSink for ProgressCalls` add `started` and `output`. Each upgrades the weak sender
exactly as `report` does (return when gone) and sends
`StartRemoteCallActivity{ call_id: id.0, activity: Some(Activity::Started(StartRemoteCallStarted{ host: call.address.to_string(), command: call.command })) }`
resp. `Activity::StderrLine(line)` through `AttachmentProgressSink::streaming(tx).remote_call_activity(..)`.
Keep it in this file (≈30 lines); see Prerequisites on the oversized-file record.

### 7. The deadline names the call in flight — `packages/tddy-agent-launch/src/start_deadline.rs`

1. `Relay` (line 140) gains `in_flight: Vec<(u64, String, String, String)>` — or a small private
   struct `InFlight{ id, host, command, last_line }`. Initialise empty at line 82.
2. `Relay::forward` (line 149): also match `Event::RemoteCallActivity(a)`: `Started` pushes a new
   entry; `StderrLine(l)` sets that id's `last_line`. Match `Event::RemoteCall(c)`: remove the entry
   with `c.call_id`.
3. Read it at expiry next to `running` (line 96): `let in_flight = relay.in_flight.last().cloned();`
   and pass it to `deadline_exceeded` (line 107, 185). When `Some`, append
   ``format!("; `{command}` on {host} was still running, last saying: {last_line}")`` — or
   ``"; `{command}` on {host} was still running"`` when `last_line` is empty.

### 8. A caller's cancel drops a start that ignores it — `start_deadline.rs:65`, `:114`

1. `run_until` gains `cancel: &CancellationToken` and a fourth `select!` arm
   `() = cancel.cancelled() => return Cancelled` — make its return an enum
   `Until::{Finished(Result<T,Status>), Expired, Cancelled}` rather than `Option`.
2. In `run`: on `Finished` return it; on `Expired` keep today's path (deadline message). On
   `Cancelled` (the caller's, not ours): give the start the same `cancel_grace` via `run_until`
   (with a token that is never cancelled, or ignore the arm), undo a session it returns, drop it
   otherwise, `relay.drain()`, and return `Status::cancelled("the session start was cancelled")` —
   unless it returned its own `Err` inside the grace, which is then returned as-is.
3. The grace run after `Expired` must not see the arm fire (we cancelled the token ourselves): pass a
   fresh `CancellationToken::new()` there.

`./test -p tddy-agent-launch` → `session_start_deadline` and
`cli_session_worktree::recorded_start_shell_tests` green.

### 9. The ledger folds in-flight calls — `packages/tddy-tool-engine/src/start_ledger/progress_fold.rs:28`

1. New arm `Some(Event::RemoteCallActivity(activity))`:
   - `Started(s)` → push `InFlightRemoteCall{ call_id: activity.call_id, host: s.host, command: command_head(&s.command), last_stderr: String::new() }`;
   - `StderrLine(l)` → for the entry with that `call_id`, `last_stderr = tail(scrub_credentials(&l))`
     (use `tddy_remote_shell::scrub_credentials`; cap at 400 chars from the end — add a
     `pub const STDERR_TAIL_CHARS` re-export from `tddy-remote-shell` if needed);
   - unknown id → ignore; set `updated_at_unix_ms`, return `true`.
2. The `RemoteCall` arm additionally `retain`s `in_flight_remote_calls` whose `call_id != call.call_id`
   (only when `call.call_id != 0`).
3. Bound `in_flight_remote_calls` to `MAX_REMOTE_CALLS` like `remote_calls`.

`./test -p tddy-tool-engine` → `start_ledger` green.

### 10. Wire up and verify

1. `cargo clippy -p tddy-remote-shell -p tddy-agent-launch -p tddy-tool-engine -p tddy-session-files --all-targets -- -D warnings` (inside `./dev`).
2. `./test -p tddy-remote-shell -p tddy-agent-launch -p tddy-tool-engine -p tddy-session-files`.
3. `cargo check -p tddy-daemon -p tddy-session-lifecycle --all-targets` (their tests gained the new match arm).
4. `./dev scripts/generated-code.sh check` (proto TS is already regenerated; must stay clean).
5. Push; read CI with `scripts/ci-status.sh` once.

## Acceptance Tests (all failing at the contract commit)

| Test | File | Fails today because |
|---|---|---|
| `a_call_still_running_is_told_as_started_with_each_stderr_line_it_writes` | `packages/tddy-remote-shell/tests/recorded_shell.rs` | `started`/`output` never called |
| `a_finished_call_is_reported_under_the_id_it_started_with_and_each_call_has_its_own` | same | id is 0, no start told |
| `a_told_stderr_line_never_carries_a_credential` | same | no line told |
| `a_one_shot_tells_its_stderr_lines_while_it_is_still_running` | `packages/tddy-remote-shell/tests/coder_shell_acceptance.rs` | default `exec_observed` tells nothing |
| `a_one_shot_dropped_before_it_ends_is_stopped_on_the_workspace_too` | same | remote process survives the drop |
| `a_hung_clone_streams_its_activity_and_the_dead_start_names_it` | `packages/tddy-agent-launch/src/cli_session_worktree.rs` (`recorded_start_shell_tests`) | no activity events; message lacks the command |
| `a_start_its_caller_cancels_is_dropped_after_the_grace_even_when_its_step_ignores_the_cancel` | `packages/tddy-agent-launch/tests/session_start_deadline.rs` | cancel is not watched; waits for the deadline |
| `a_call_still_running_is_on_the_record_with_the_last_line_it_wrote` | `packages/tddy-tool-engine/tests/start_ledger.rs` | activity not folded |
| `a_call_that_ended_leaves_the_in_flight_list_and_joins_the_log` | same | same |
| `an_in_flight_line_never_carries_a_credential` | same | same |

## Prerequisites (Step 2b cross-check)

| Item | Verdict | Note |
|---|---|---|
| `packages/tddy-agent-launch/docs/code-issues/oversized-file-cli-session-worktree.md` (544/500, unclaimed) | ⚠ during | Step 6 adds ≈30 production lines. Not moved here (engine-only moves; out of a bug fix's scope). At wrap: update its measurement history. |
| [2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md](../todo/2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md) | ℹ related | Not resolved. The live `remote_call_activity` this adds is what its option 1 ("report progress while the clone runs") needs. |
| `tddy-remote-shell`, `tddy-tool-engine` code issues | — | none touching these files |

## Technical Debt & Production Readiness

- [ ] TODO (file at wrap in `docs/dev/todo/`): `SshShell` one-shots have no remote process-group
      cleanup either; an ssh drop relies on SIGHUP reaching the remote shell. Out of scope (the
      incident was Coder).
- [ ] Interim stdout lines of a Coder pty are told as "stderr" lines (merged pty) — documented, intended.

## Decisions & Trade-offs

- **Observer, not a field on `ExecRequest`**: `ExecRequest` is `Clone + Eq` and recorded by the
  in-memory double; a callback there would break both. A defaulted trait method keeps every other
  transport and double compiling unchanged.
- **Kill by pgid file, not by parsing a marker from the stream**: the command's output is already
  interleaved with the wrapper's; a file on the workspace is unambiguous and needs no stream surgery.
- **Drop is the one cleanup path**: deadline grace-drop, caller cancel (step 8) and any future abort
  all end in dropping the exec future, so the guard covers them all.
- **CancelTask handled in `StartDeadline`, not in the worktree step**: one place, every step; no
  token threading through `CliWorktreeStart`'s eight constructors.

## TODO

- [x] Create/update PRD documentation
- [x] Create changeset
- [x] Contract (proto, traits, record field, test double) and failing tests
- [ ] Green steps 1–10
- [ ] `/pr-wrap`
