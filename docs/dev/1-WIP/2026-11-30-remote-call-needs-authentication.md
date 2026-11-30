# Changeset: a remote clone that stops on a credential prompt fails at once, needing authentication

**Date**: 2026-11-30
**Status**: 🚧 In Progress — contract + failing tests committed; green pending (executor: Muse Code)
**Type**: Bug Fix
**Work item**: n20 (queue `01a20f10-4a30-7df1-8c63-d12aec760d68`) — PR B of the remote-clone credential hang
**Stacked on**: n19, `fix/remote-call-visibility-and-cleanup` (draft PR #1082). n19 owns
`exec_observed`, `ExecObserver`, `RemoteCallId`, the activity events and the Coder drop guard that
kills the remote process group. **Do not re-implement any of it here**: this PR *uses* it. Green n19
first, or rebase onto its green before step 2.

## Affected Packages

`tddy-remote-shell`, `tddy-git`, `tddy-service` (proto), `tddy-session-files`, `tddy-agent-launch`,
`tddy-tool-engine`, `tddy-daemon-rpc`; generated TS in `tddy-client-web`, `tddy-rust-typescript-tests`.

## Summary

On Coder workspace `remote-big`, `GIT_ASKPASS` is `coder gitaskpass`. For an org with no linked
account it prints *"Open the following URL to authenticate with Git: https://…/external-auth/github"*
and blocks. `GIT_TERMINAL_PROMPT=0` (#1079) does not stop an askpass program, so the clone waited
until the 600 s start deadline cut it. n19 makes that hang visible and cleans it up; this PR makes it
**not a hang**: the clone's stderr is watched, the prompt is recognised, the command is stopped on the
target, and the start fails `FAILED_PRECONDITION` telling the operator where to authenticate — in
under 2 s.

**`GIT_ASKPASS` is not cleared.** Clearing it breaks Coder external auth for an account that *is*
linked, and loses the URL that tells the operator what to do.

## State A → State B

| | A (n19) | B (this changeset) |
|---|---|---|
| Clone waiting on `coder gitaskpass` | runs to the 600 s start deadline, then is killed | stopped on the target as soon as it prints the URL |
| Call result | `TimedOut` / deadline | `RemoteShellError::NeedsAuthentication{address, kind, url}` |
| Start status | `DEADLINE_EXCEEDED …worktree step…` | `FAILED_PRECONDITION`: `<host> needs authentication (<kind>) at <url>: <advice>` |
| Stream | — | `StartSessionEvent.needs_authentication{host, kind, url, advice}` right before the failure |
| `StartRemoteCall.outcome` | — | `OUTCOME_NEEDS_AUTHENTICATION` |
| Start record | `error` only | + `error_kind = "needs_authentication"`, `needs_authentication{host, kind, url, advice}` |
| Operator | nothing | one `warning` operator notification naming host, url, advice |
| A slow clone printing progress | runs | runs (never cut off — only the four prompt shapes match) |

## Contract already committed (do not redesign)

- **`tddy-remote-shell`**
  - `src/auth_prompt.rs`: `AuthPromptKind{CoderExternalAuth, GitCredentialPrompt, GithubSamlSso, SshPublickeyDenied}`
    with `as_str()` and `advice()` (done); `AuthPrompt{kind, url}`; `classify_auth_prompt(line) -> Option<AuthPrompt>` —
    **stub returning `None`** (`FIXME(n20 green)`). Re-exported from `lib.rs`.
  - `ExecRequest.fail_on_auth_prompt: bool` (default `false`) and the builder `ExecRequest::fail_on_auth_prompt()` (done).
  - `RemoteShellError::NeedsAuthentication{address, kind, url}` with its `Display` (done, `src/error.rs`).
  - `RemoteCallOutcome::NeedsAuthentication`, and `RecordedShell` already maps the error to it (`src/recorded.rs`).
- **Proto** `session.proto`: `StartSessionEvent.needs_authentication = 10`,
  `message StartNeedsAuthentication{host, kind, url, advice}`, `StartRemoteCall.Outcome.OUTCOME_NEEDS_AUTHENTICATION = 4`.
- **`tddy-session-files`**: `AttachmentProgressSink::needs_authentication(StartNeedsAuthentication)` — **stub, sends nothing**.
- **`tddy-agent-launch`** (`src/cli_session_worktree.rs`): `remote_checkout_failed(progress, &RemoteCheckoutError) -> Status`
  — extracted from the old inline `map_err`, keeps today's `INTERNAL` behaviour (`FIXME(n20 green)`);
  `ProgressCalls::report` maps `Ended::NeedsAuthentication` to `Outcome::Unreachable` (`FIXME(n20 green)`).
- **`tddy-tool-engine`** (`src/start_ledger.rs`): `StartLedgerRecord.error_kind`, `.needs_authentication`
  (both `#[serde(default)]`), `StartNeedsAuthenticationRecord`, `ERROR_KIND_NEEDS_AUTHENTICATION`,
  `trait StartAttention`, `StartLedger::with_attention` — **stores the hook, never calls it** (`FIXME(n20 green)`).

## Green steps (in order; each ends with its scoped test command)

Run everything inside `./dev`. Scope builds to the packages named.

### 1. The classifier — `packages/tddy-remote-shell/src/auth_prompt.rs` (`classify_auth_prompt`)

Replace the stub. Match on the line with leading/trailing whitespace trimmed and a leading `remote: `
stripped. Case-insensitive substring checks are enough; no regex crate (do **not** add one).

1. Contains `"open the following url to authenticate"` → `CoderExternalAuth`, url = the first token
   starting with `http://` or `https://` after the `:`.
2. Contains `"could not read username"` **or** `"terminal prompts disabled"` → `GitCredentialPrompt`, url `None`.
3. Contains `"saml sso"` → `GithubSamlSso`, url `None`. Additionally a line whose first `https://` token
   contains `/sso?authorization_request=` (or ends `/sso`) → `GithubSamlSso` with that token as url.
4. Contains `"permission denied (publickey"` → `SshPublickeyDenied`, url `None`.
5. Every url goes through `crate::scrub_credentials` and has trailing `.`, `,`, `'`, `"`, `)` trimmed.

`cargo test -p tddy-remote-shell --test auth_prompt` → 6 pass.

### 2. The watch — new private items in `packages/tddy-remote-shell/src/auth_prompt.rs`

1. `pub(crate) struct AuthWatch<'a> { also: &'a dyn ExecObserver, hit: std::sync::Mutex<Option<AuthPrompt>>, found: tokio::sync::Notify }`
   implementing `ExecObserver`: forward every line to `also` first, then when `hit` is still `None`
   and `classify_auth_prompt(line)` is `Some`, store it and `found.notify_one()`.
2. `impl AuthWatch { pub(crate) async fn race(&self, address: ShellAddress, run: impl Future<Output = Result<ExecOutput, RemoteShellError>>) -> Result<ExecOutput, RemoteShellError> }`:
   `tokio::pin!(run); tokio::select! { biased; () = self.found.notified() => {}, result = &mut run => { if no hit return result; } }`
   then (a prompt was seen) **drop `run`** — that drop is what stops the command: n19's
   `RemoteGroupGuard` kills the Coder remote group; `kill_on_drop` kills a local/ssh child — and return
   `Err(NeedsAuthentication{address, kind, url})`. A prompt seen and the command then exiting by itself
   (git's `could not read Username`, exit 128) is also `NeedsAuthentication`: check `hit` after `run` ends.
3. `pub(crate) async fn watched(address, request: ExecRequest, observer: &dyn ExecObserver, run: impl AsyncFnOnce(ExecRequest, &dyn ExecObserver) -> Result<…>)`
   — or the executor's equivalent shape: when `!request.fail_on_auth_prompt` call `run(request, observer)`
   untouched; otherwise build `AuthWatch{also: observer}` and `race` `run(request, &watch)`.
   If `AsyncFnOnce` lifetimes fight, inline the `if` + `AuthWatch` + `race` in each transport (4 sites).

### 3. Every transport honours the flag

n19 moves each transport's `exec` body into `exec_observed` and makes `exec` delegate with a no-op
observer (n19 steps 2 and 4). On top of that, wrap the **body** of each `exec_observed` in step 2's
`watched`:

- `CoderShell` — `packages/tddy-remote-shell/src/coder.rs:386` (n19's `exec_observed`).
- `LocalShell` — `packages/tddy-remote-shell/src/local.rs:60`.
- `SshShell` — `packages/tddy-remote-shell/src/ssh.rs:88`.
- `InMemoryShell` — `packages/tddy-remote-shell/src/in_memory.rs:216` and its `exec_observed` (~:248):
  for `Scripted::ComplainsThenHangs(stderr)` with `request.fail_on_auth_prompt`, feed each line of
  `stderr` through the watch (both from `exec`, using a no-op observer, and from `exec_observed`) and
  return `NeedsAuthentication{address: self.address.clone(), ..}` on the first hit instead of pending.
  Without the flag keep today's `pending()`.

`RecordedShell` needs nothing: it forwards to the inner `exec_observed` (n19 step 1).

`cargo test -p tddy-remote-shell` → incl.
`a_one_shot_that_stops_on_a_credential_prompt_fails_needing_authentication_and_is_stopped` and
`a_slow_one_shot_printing_progress_is_not_cut_off_by_the_auth_prompt_watch`.

### 4. The clone and the fetch ask for it — `packages/tddy-git/src/remote_checkout.rs:47`

`transfer()` appends `.fail_on_auth_prompt()`. Leave `NON_INTERACTIVE_GIT` (line 43) as it is — no
`GIT_ASKPASS=`. `RemoteCheckoutError::Shell` already carries the error through.

`cargo test -p tddy-git --test remote_checkout_acceptance` → incl. the two new tests.

### 5. The outcome reaches the record

1. `packages/tddy-agent-launch/src/cli_session_worktree.rs:333`: `Ended::NeedsAuthentication => (Outcome::NeedsAuthentication, 0)`; drop the FIXME.
2. `packages/tddy-tool-engine/src/start_ledger/remote_calls.rs:14`: add `RemoteCallOutcome::NeedsAuthentication`
   and map `Ok(StartCallOutcome::NeedsAuthentication)` to it at line ~57.

### 6. The start fails its precondition and tells the stream

1. `packages/tddy-session-files/src/attachment_progress.rs` `needs_authentication`: send
   `StartSessionEventKind::NeedsAuthentication(needs)`, shaped exactly like `remote_call`.
2. `remote_checkout_failed` (`packages/tddy-agent-launch/src/cli_session_worktree.rs`, after `remote_worktree_through`):
   match `RemoteCheckoutError::Shell(RemoteShellError::NeedsAuthentication{address, kind, url})` →
   `progress.needs_authentication(StartNeedsAuthentication{ host: address.to_string(), kind: kind.as_str().into(), url: url.clone().unwrap_or_default(), advice: kind.advice().into() })`
   and `Status::failed_precondition(scrub_credentials(&error.to_string()))`. Every other error keeps the `INTERNAL` arm.

`./test -p tddy-agent-launch` → `needs_auth_tests` (2) green.

### 7. The ledger folds it — `packages/tddy-tool-engine/src/start_ledger/progress_fold.rs:12`

1. New arm `Some(Event::NeedsAuthentication(n))` → `record.needs_authentication = Some(StartNeedsAuthenticationRecord{ host, kind, url: (!n.url.is_empty()).then_some(n.url), advice })`,
   `updated_at_unix_ms`, return `true`.
2. `apply_ending` (`start_ledger.rs`, `Ending::Failed`): when `record.needs_authentication.is_some()`
   set `record.error_kind = Some(ERROR_KIND_NEEDS_AUTHENTICATION.into())`. Not on `Cancelled` or `Succeeded`.

### 8. The operator is told — `packages/tddy-tool-engine/src/start_ledger.rs` (`record_until_end`)

After the final `ledger.persist(&record)`: when `record.error_kind == Some(ERROR_KIND_NEEDS_AUTHENTICATION)`
and `ledger.attention` is `Some`, call `attention.needs_authentication(&record)` once. Remove the FIXME
in `with_attention`.

`./test -p tddy-tool-engine` → `start_ledger_needs_authentication` (2) and `start_ledger` green.

### 9. The daemon publishes it — `packages/tddy-daemon-rpc/src/exec_tool/project_home.rs:443` (`start_ledger_of`)

Attach `.with_attention(Arc::new(NotifyOperatorOfStart{ home: HomeCaller{session_id, project_id}, port: <the DaemonProjectHome clone> }))`.
`NotifyOperatorOfStart::needs_authentication` spawns (`tokio::runtime::Handle::try_current()`, never
blocks) `ProjectHomeNotifyPort::notify_operator(&home, OperatorNotice{ title: format!("A start needs authentication on {host}"), body_markdown: format!("Open {url} — {advice}"), level: NotificationLevel::Warning, sound: false })`,
`log::warn!`ing an `Err`. `start_ledger_of` has only `home_session_id`; if `project_id` is not at hand
there, thread it from its callers or add a `start_ledger_for(&HomeCaller)` beside it. Put the struct in
`exec_tool/project_home/notify.rs`. No new test (the hook is covered in tool-engine; this is wiring):
`cargo check -p tddy-daemon-rpc --all-targets`.

### 10. Verify

1. `./dev scripts/generated-code.sh check` — the proto TS was regenerated in the contract commit; must stay clean.
2. `cargo clippy -p tddy-remote-shell -p tddy-git -p tddy-agent-launch -p tddy-tool-engine -p tddy-session-files -p tddy-daemon-rpc --all-targets -- -D warnings` (inside `./dev`).
3. `./test -p tddy-remote-shell -p tddy-git -p tddy-agent-launch -p tddy-tool-engine -p tddy-session-files`.
4. n19's `a_hung_clone_streams_its_activity_and_the_dead_start_names_it` must stay green: it runs an
   **unflagged** request, so it still hangs to the deadline. Do not flag it.
5. Push; read CI once with `scripts/ci-status.sh`.

## Acceptance Tests (failing at the contract commit)

| Test | File | Fails today because |
|---|---|---|
| `coders_external_auth_prompt_is_recognised_with_its_url` (+4 more kinds/negatives, scrub) | `packages/tddy-remote-shell/tests/auth_prompt.rs` | classifier stub returns `None` |
| `a_one_shot_that_stops_on_a_credential_prompt_fails_needing_authentication_and_is_stopped` | `packages/tddy-remote-shell/tests/coder_shell_acceptance.rs` | nothing watches the stderr; still waiting after 2 s |
| `a_slow_one_shot_printing_progress_is_not_cut_off_by_the_auth_prompt_watch` | same | **passes already** — the guard against over-matching; must stay green |
| `a_clone_stopped_on_a_credential_prompt_fails_at_once_needing_authentication` | `packages/tddy-git/tests/remote_checkout_acceptance.rs` | `transfer()` does not flag; the in-memory clone hangs |
| `a_clone_and_a_fetch_fail_on_an_auth_prompt_and_never_clear_the_askpass` | same | `fail_on_auth_prompt` is `false` |
| `a_cut_stopped_on_a_credential_prompt_fails_its_precondition_telling_the_operator_what_to_do` | `packages/tddy-agent-launch/src/cli_session_worktree_needs_auth_tests.rs` | `INTERNAL`, no event |
| `any_other_failed_cut_stays_internal_and_tells_no_prompt` | same | passes already (regression guard) |
| `a_start_stopped_on_a_credential_prompt_is_recorded_needing_authentication_and_told` | `packages/tddy-tool-engine/tests/start_ledger_needs_authentication.rs` | event not folded, hook not called |
| `a_start_failing_for_another_reason_has_no_error_kind_and_tells_no_one` | same | passes already (regression guard) |

## Prerequisites (Step 2b cross-check)

| Item | Verdict | Note |
|---|---|---|
| n19 green (`fix/remote-call-visibility-and-cleanup`) | ⛔ before step 2 | The Coder test's "process is gone" relies on n19's `RemoteGroupGuard`; step 3 wraps n19's `exec_observed` bodies. |
| `packages/tddy-agent-launch/docs/code-issues/oversized-file-cli-session-worktree.md` | ⚠ during | `remote_checkout_failed` adds ≈15 lines; the tests live in a sibling file to keep it from growing more. |
| `docs/dev/todo/2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md` | ℹ related | Not resolved: a legitimately slow clone still meets the 600 s start deadline. |

## Decisions & Trade-offs

- **Flag on `ExecRequest`, not a wrapper shell**: `ExecRequest` stays `Clone + Eq` (a `bool`), every
  wrapping shell forwards it untouched (`..request`), and the in-memory double records it so a test can
  assert the clone asked for it.
- **Fail at once on the URL** (findings' recommendation): the URL is the whole answer; waiting longer
  only burns the start's budget.
- **Notify via a ledger hook** (`StartAttention`), not from the worktree step: the step runs on the
  target's daemon, which may not be the orchestrator's; the ledger is where the orchestrator's home
  session is known, and `tddy-tool-engine` stays free of the daemon's notification service.
- **A proto event before the failure** rather than status details: `tddy_rpc::Status` is `{code, message}`
  only; an event survives the peer-forwarded stream as every other start event does.
- **Don't clear `GIT_ASKPASS`** (brief).

## TODO

- [x] Changeset
- [x] Contract and failing tests
- [ ] Green steps 1–10 (executor)
- [ ] `/pr-wrap`
- [ ] TODO at wrap: `SshShell` remote-group cleanup is still n19's open TODO; an ssh clone stopped on a prompt relies on SIGHUP.
