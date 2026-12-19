# Changeset: Renew Active Local CLI Session Tokens on Disk for `tddy-tools`

**Date**: 2026-12-15
**PR**: [#1249](https://github.com/uppin/tddy-coder/pull/1249)
**Status**: 🚧 In Progress (green + validated 2026-12-19; wrap pending)
**Type**: Feature
**Complexity**: 4 — multi-crate change (`tddy-session-tool-client`, `tddy-session-split`, `tddy-agent-launch`), background timer/cancellation concurrency semantics, integration tests
**Snapshot mode:** full

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-15-orch-cli-token-renewal-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Keep short-lived `tddy-tools` CLI invocations (`tddy-tools send`, `monitor`, `call-tool`, `list-tools`) authenticated past the 24 h `AGENT_TOKEN_TTL` in long-running local CLI sessions:
- Write each local session's minted agent token atomically (`0600`) to `<session_dir>/agent-session-token` and export `TDDY_REMOTE_SESSION_TOKEN_FILE`.
- Run a daemon-side periodic renewal task for each active local session that renews via `SessionTokens::renew_agent` before the 6 h margin and atomically replaces the token file, stopping cleanly on exit/cancel/refusal.
- Read the freshest token from `TDDY_REMOTE_SESSION_TOKEN_FILE` in `tddy-session-tool-client::session_token::current_session_token()`.
- On resume, overwrite `<session_dir>/agent-session-token` with the freshly minted token and re-arm renewal so even a live reattached tmux session picks up the new token immediately.

## Boundaries

This PR explicitly does **not**:
- Fix `tddy-tools git-ssh`, `owner_subject`, `SettleOwnSshKey`, or `shim_script.sh` — those are owned by `n1` (`feature/orch-git-ssh/git-ssh-wrapper`).
- Use `hook_token` to mint or refresh agent tokens (explicitly rejected in `docs/dev/todo/2026-11-28-orchestrator-dead-end-on-expired-token.md`).
- Implement operator notification on token refusal (gap #2 of `docs/dev/todo/2026-11-28-orchestrator-dead-end-on-expired-token.md` stays open in that TODO entry).
- Change split sessions' LiveKit room token renewal or target sessions' hook-log shim.
- Note on shared files with standalone sibling `n1`: both nodes edit `cli_agent_steps.rs`, `resumed_wiring.rs`, `opencode_cli_spawn.rs`, and `opencode_cli_spawn/resume.rs` on disjoint lines (whichever merges second rebases trivially).

## Placement

**Streak:** `#orch-git-ssh` — n2 of 2
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no other node of the streak, and `n1` depends on nothing here.

## Dependencies

None — standalone PR based on `master`.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| — | — | — | — |

## Draft PR contract

First push (commit 2, after docs commit 1) publishes:
- `tddy_session_tool_client::session_token::SESSION_TOKEN_FILE_ENV` and `resolve_current_session_token` helper surface.
- `tddy_session_split::split_ports::SplitSessions::session_tokens_cloned(&self) -> Option<SessionTokens>`.
- `tddy_agent_launch::agent_token_renewal` public surface (`SESSION_TOKEN_FILE_NAME`, `SESSION_TOKEN_FILE_MODE`, `session_token_file_path`, `write_session_token_file`, `run_agent_token_renewal_step`, `spawn_session_token_file_renewal`, `TokenRenewalStepOutcome`), compiling cleanly with `// TODO(n2): implement` bodies.
- Failing acceptance tests and unit/integration tests pinning file-backed token lookup, owner-only token file write, daemon-side renewal before the 6 h margin, stop-on-cancel/expiry, and resume token refresh.

## Green wave

**Wave:** 1 of 1
**Greenable independently:** yes — standalone PR on `master`, all tests exercise only n2's own surface with real `SessionTokens` + tempdir files.
**Concurrent with:** n1 ([#1243](https://github.com/uppin/tddy-coder/pull/1243), `feature/orch-git-ssh/git-ssh-wrapper`)
**Blocks:** none

The streak's real dependency edges:

    (n1, n2: standalone)

## Prerequisites

Open items in `packages/*/docs/code-issues/` and [`docs/dev/todo/`](../todo/) this change runs into:

| Item | Verdict | What this change does about it |
|---|---|---|
| [`2026-11-28-orchestrator-dead-end-on-expired-token.md`](../todo/2026-11-28-orchestrator-dead-end-on-expired-token.md) | ⚠ **During** | Gap #1 (refreshing the token via an owner-only file in `<session_dir>` on renewal and resume without restarting the agent) is closed here; gap #2 (operator notification on exec-tool refusal) stays open, so this file is narrowed on wrap and NOT deleted. Honors the recorded rejection of `hook_token`-minted tokens. |
| `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md` (541 lines, unclaimed) | ⚠ **During** | Recorded, not split here. Keep the resume hook to a 1-line call into `agent_token_renewal`. |
| `packages/tddy-agent-launch/docs/code-issues/complexity-cli-agent-steps-wire-session-agent.md` (unclaimed) | ⚠ **During** | Recorded, not split here. Keep all token-file logic inside `agent_token_renewal.rs` and call a single helper from `session_tool_env`. |

## Affected Packages

- **tddy-session-tool-client**: [README.md](../../packages/tddy-session-tool-client/README.md) — `SESSION_TOKEN_FILE_ENV`, file-backed `current_session_token()` choosing freshest token
- **tddy-session-split**: [README.md](../../packages/tddy-session-split/README.md) — `SplitSessions::session_tokens_cloned()`
- **tddy-agent-launch**: [README.md](../../packages/tddy-agent-launch/README.md) — new `agent_token_renewal.rs` module + start/resume wiring exporting `TDDY_REMOTE_SESSION_TOKEN_FILE` and running per-session renewal

## Related Feature Documentation

- [PRD: Renew Active Local CLI Session Tokens on Disk for `tddy-tools`](./2026-12-15-orch-cli-token-renewal-prd.md)
- [tddy-session-tool-client session-token-renewal.md](../../packages/tddy-session-tool-client/docs/session-token-renewal.md)

## Summary

Adds an owner-only session token file (`<session_dir>/agent-session-token`), daemon-side periodic renewal before the 6 h margin via `SessionTokens::renew_agent`, and file-backed token reading in `tddy-session-tool-client` so short-lived `tddy-tools` CLI commands stay authenticated in sessions running past 24 h.

## Background

See [PRD](./2026-12-15-orch-cli-token-renewal-prd.md) and [initial-discovery.md](./2026-12-15-orch-cli-token-renewal-initial-discovery.md).

## Scope

- [ ] **Package Documentation**: Update package docs and narrow `2026-11-28-orchestrator-dead-end-on-expired-token.md` on wrap
- [x] **Implementation**: Complete token-file lookup, daemon-side renewal task, and start/resume wiring (✅ validated 2026-12-19; project-home mains and daemon-restart re-arm are not covered — see Validation Results)
- [x] **Testing**: All acceptance and unit/integration tests passing (scoped, per the orchestrator; hermeticity of pre-existing sibling tests is a WARNING below)
- [x] **Integration**: Scoped package test suites passing (tddy-session-tool-client, tddy-session-split, tddy-agent-launch, tddy-session-lifecycle; tddy-tools builds)
- [ ] **Technical Debt**: Production readiness gaps addressed (open: see `### From @validate-changes`)
- [ ] **Code Quality**: Scoped clippy (`-D warnings`), `cargo fmt`, and code review complete

## Technical Changes

### State A (Current)

- `tddy-session-tool-client/src/session_token.rs`: `current_session_token()` checks only in-memory `RENEWED_TOKEN` (populated only by `tddy-tools --mcp`) and then `TDDY_REMOTE_SESSION_TOKEN`.
- `cli_agent_steps.rs:275-291` (`session_tool_env`) exports `TDDY_REMOTE_SESSION_TOKEN` as an immutable spawn-time env var; unmanaged CLI sessions run no `tddy-tools --mcp` and never renew their token.
- After 24 h (`AGENT_TOKEN_TTL`), `tddy-tools send` / `monitor` / `call-tool` fail `UNAUTHENTICATED`.

### State B (Target)

- `tddy-session-tool-client/src/session_token.rs`:
  - Exports `pub const SESSION_TOKEN_FILE_ENV: &str = "TDDY_REMOTE_SESSION_TOKEN_FILE";`.
  - `current_session_token()` (built over testable `resolve_current_session_token`) checks `SESSION_TOKEN_FILE_ENV`, in-memory `RENEWED_TOKEN`, and `TDDY_REMOTE_SESSION_TOKEN`: when a non-empty token is read from the file and/or `RENEWED_TOKEN`, selects the candidate with the latest `SessionTokenVerifier::unverified_expiry` (falling back cleanly to env when no file env var is set; never shadowing a freshly daemon-renewed file with an older env var or older in-memory token).
- `tddy-session-split/src/split_ports.rs`:
  - Adds `pub fn session_tokens_cloned(&self) -> Option<tddy_daemon_auth::SessionTokens>`.
- `tddy-agent-launch/src/agent_token_renewal.rs` (new):
  - `SESSION_TOKEN_FILE_NAME = "agent-session-token"` inside `session_dir`, written atomically with mode `0o600` (`write_session_token_file`).
  - `run_agent_token_renewal_step(fs, tokens, session_id, token_file, current_token, now_unix, margin)` checks `unverified_expiry(current_token)` against `now_unix + margin`; when due, calls `tokens.renew_agent(current_token, session_id)` and atomically rewrites `token_file`. Never revives an expired token.
  - `spawn_session_token_file_renewal` runs the periodic loop under a cancellation token (triggered when the agent exits or is stopped/cancelled, or when renewal is refused).
- `tddy-agent-launch` wiring (`cli_agent_steps.rs`, `resumed_wiring.rs`, `opencode_cli_spawn.rs`, `resume.rs`):
  - On local start and resume with a `session_tool_token`, writes `<session_dir>/agent-session-token` (`0o600`), exports `TDDY_REMOTE_SESSION_TOKEN_FILE=<path>` alongside `TDDY_REMOTE_SESSION_TOKEN`, and arms `spawn_session_token_file_renewal` (cancelled on agent exit when an exit hook runs, and registered on `task_registry` so daemon shutdown cancels it cleanly).

### Delta (What's Changing)

#### `tddy-session-tool-client`
- `src/session_token.rs`: add `SESSION_TOKEN_FILE_ENV`, `resolve_current_session_token`, update `current_session_token()`, update `tddy-tools/src/server.rs`'s `REMOTE_ROUTE_VARS` test guard if needed (checked in green).

#### `tddy-session-split`
- `src/split_ports.rs`: expose `pub fn session_tokens_cloned(&self) -> Option<tddy_daemon_auth::SessionTokens>`.

#### `tddy-agent-launch`
- `src/agent_token_renewal.rs` (new): token file write/path + single-step renewal + cancellable periodic task.
- `src/lib.rs`: declare `pub mod agent_token_renewal;`.
- `src/cli_agent_steps.rs` & `src/cli_agent_steps/resumed_wiring.rs`: write `<session_dir>/agent-session-token` (`0o600`) and include `TDDY_REMOTE_SESSION_TOKEN_FILE` in `session_tool_env`.
- `src/opencode_cli_spawn.rs` & `src/opencode_cli_spawn/resume.rs`: spawn per-session renewal task when `session_tool_token` is present and cancel it on exit.

## Implementation Milestones (Numbered Green Steps)

1. **Green step 1 — File-backed token resolution (`tddy-session-tool-client`)**:
   - Implement `resolve_current_session_token` and update `current_session_token()` to read `TDDY_REMOTE_SESSION_TOKEN_FILE` and prefer the freshest token by `unverified_expiry`.
   - Verify `./test -p tddy-session-tool-client`.
2. **Green step 2 — `SessionTokens` accessor + `agent_token_renewal` module (`tddy-session-split`, `tddy-agent-launch`)**:
   - Implement `SplitSessions::session_tokens_cloned()`.
   - Implement `write_session_token_file` (`0o600` atomic), `run_agent_token_renewal_step` (margin check + `SessionTokens::renew_agent` + atomic overwrite), and `spawn_session_token_file_renewal` (periodic loop with cancellation).
   - Verify `./test -p tddy-session-split -p tddy-agent-launch`.
3. **Green step 3 — Start & resume wiring (`tddy-agent-launch`, `tddy-session-lifecycle`)**:
   - Export `TDDY_REMOTE_SESSION_TOKEN_FILE` in `session_tool_env` after writing `<session_dir>/agent-session-token`, and arm/cancel the renewal task in `opencode_cli_spawn.rs` and `opencode_cli_spawn/resume.rs`.
   - Verify `./test -p tddy-agent-launch -p tddy-session-lifecycle`.
4. **Green step 4 — Verification & lint**:
   - Run scoped `cargo clippy` (`-D warnings`), `cargo fmt --all --check`, and scoped `./test -p ...` for all touched packages.

## Testing Plan

### Testing Strategy

- **Integration / acceptance tests**:
  - `tddy-session-tool-client/tests/session_token_file.rs`: real UDS daemon + real `SessionTokens` proving a fresh `dispatch_session_tool` call with an expired env `TDDY_REMOTE_SESSION_TOKEN` succeeds once `TDDY_REMOTE_SESSION_TOKEN_FILE` holds a renewed token, and prefers the fresher token between file and in-memory renewal.
  - `tddy-agent-launch/tests/agent_token_file_renewal.rs`: real `SessionTokens` + real temp `session_dir` proving (a) initial token file written `0600`, (b) daemon renewal refreshes the file before the 6 h margin so it outlives the original expiry, (c) expired token is refused and never revived, (d) cancellation stops the periodic task cleanly.
  - `tddy-session-lifecycle/tests/session_tool_env_acceptance.rs`: extend to verify an ordinary local CLI session exports `TDDY_REMOTE_SESSION_TOKEN_FILE` pointing at `<session_dir>/agent-session-token` (`0600`) holding the minted token, and resume updates that same file with a fresh token.

### Coverage Requirements

- [x] Happy path: daemon renews token file before 6 h margin; short-lived CLI call succeeds past original spawn token expiry.
- [x] Resume refresh: resuming overwrites `<session_dir>/agent-session-token` with a freshly minted token.
- [ ] Error scenarios: expired token is not revived ✅; file permissions are `0600` ✅; missing/blank/unreadable file falls through to env — ⚠️ implemented (`token_from_file`) but **no test** pins it
- [ ] Edge cases: cancellation stops background renewal loop ✅; ⚠️ `NotDue` (> 6 h left, no rewrite) has **no test**; ⚠️ unset `TDDY_REMOTE_SESSION_TOKEN_FILE` keeping env behaviour is covered only incidentally by pre-existing tests; ⚠️ the `expiry`-based choice between file and memory is never exercised with real signed tokens (test tokens are opaque strings)

## Acceptance Tests

### `tddy-session-tool-client`
- [x] **Acceptance**: `a_tool_call_reads_the_renewed_token_from_the_token_file_past_the_spawn_tokens_expiry` (`packages/tddy-session-tool-client/tests/session_token_file.rs`)
- [x] **Acceptance**: `a_fresher_token_in_the_file_beats_an_older_in_memory_or_env_token` (`packages/tddy-session-tool-client/tests/session_token_file.rs`)

### `tddy-agent-launch`
- [x] **Acceptance**: `write_session_token_file_writes_an_owner_only_file_in_the_session_directory` (`packages/tddy-agent-launch/tests/agent_token_file_renewal.rs`)
- [x] **Acceptance**: `daemon_renewal_rewrites_the_owner_only_token_file_before_the_six_hour_margin` (`packages/tddy-agent-launch/tests/agent_token_file_renewal.rs`)
- [x] **Acceptance**: `daemon_renewal_never_revives_an_already_expired_token` (`packages/tddy-agent-launch/tests/agent_token_file_renewal.rs`)
- [x] **Acceptance**: `cancelling_a_sessions_renewal_task_stops_future_rewrites` (`packages/tddy-agent-launch/tests/agent_token_file_renewal.rs`)

### Added beyond the plan 🆕
- [x] `a_renewal_task_ends_by_itself_once_its_token_file_is_gone` (`packages/tddy-agent-launch/tests/agent_token_file_renewal.rs`)
- [x] `cancelling_a_sessions_renewal_cancels_only_that_sessions_renewal_tasks` (same file; drives `cancel_session_token_file_renewal`, the stop/delete path)

### `tddy-session-lifecycle`
- [x] **Acceptance**: `an_ordinary_sessions_agent_gets_an_owner_only_token_file_refreshed_on_resume` (`packages/tddy-session-lifecycle/tests/session_tool_env_acceptance.rs`)

## Technical Debt & Production Readiness

*(Populated during development)*

## Decisions & Trade-offs

- **Owner-only file `<session_dir>/agent-session-token` (operator-confirmed 2026-12-15)**: lives beside `.session.yaml` and `agent-system-prompt.md` (already `os_user`-owned, never in the git worktree, automatically removed on session delete, stable path across start/reattach/resume).
- **Daemon-side renewal via `SessionTokens::renew_agent`**: works even for unmanaged CLI sessions that run no `tddy-tools --mcp` and even if no `tddy-tools` CLI command runs for 20+ hours; preserves the rule that `hook_token` never mints tokens and expired tokens are never revived.
- **A guard cancels renewal unless the launch succeeds (code decision, not in the plan)**: `rearm_session_token_file_renewal` returns a `SessionTokenRenewal` whose `Drop` cancels the task; `keep_running()` is called only after the harness launch returns `Ok` (start: `opencode_cli_spawn.rs`; resume: `resume.rs`). A failed start/resume therefore leaves no orphaned renewal loop. Consequence: on a failed *resume* the earlier renewal was already cancelled by the re-arm, so a still-live reattached agent is left unrenewed (INFO).
- **Stop/delete cancel through `spawn_termination` (`terminate_task.rs`)**: `cancel_session_token_file_renewal` runs before the termination task is spawned, matching tasks by `kind_prefix = agent-token-renewal` + `session_id`. Delete reaches it because delete stops through the same path; the loop additionally ends by itself when its token file is gone.
- **The loop ends when the token file is gone**: each tick checks `fs.exists(token_file)`; a deleted session directory ends the task with an info log and never recreates the file (tested).
- **A refused renewal ends the loop for good**: expired / wrong-session / unreadable token → `Refused` → warn + return; the (expired) file is left in place. Only a resume re-mints. A failed *write* is retried on the next 15 min check until the token expires.
- **Constants are duplicated, not shared**: `tddy-agent-launch` does not depend on `tddy-session-tool-client`, so `SESSION_TOKEN_FILE_ENV` and `RENEWAL_MARGIN` (6 h) exist in both crates with "must match" comments. Nothing enforces it (see `### From @validate-changes`).
- **`TDDY_REMOTE_SESSION_TOKEN_FILE` added to `tddy-tools` `REMOTE_ROUTE_VARS`** (`server.rs` test guard only, no production change) so tests run inside a tddy session do not inherit a real file path.
- **The token file is not carried in the session pointer**: the pointer's `remote` map is built from `tool_server_env`, while the file env is exported through `process_env` only. A `tddy-tools` run that has no `TDDY_*` env and finds its session through the pointer keeps the old behaviour (no file token).
- **Renewal is a `TaskRegistry` task (`kind = agent-token-renewal`)** wrapping the public `spawn_session_token_file_renewal` loop, so daemon shutdown cancels it with every other task; the exit hook (`cancelling_renewal_on_exit`) cancels it when the agent exits, except an `in_tmux` agent without an exit hook of its own (a kept pane needs no new hook), which relies on stop/delete/expiry instead.
- **File wins over env, memory only wins when it expires later**: `resolve_current_session_token` uses `unverified_expiry` (a scheduling hint, not a trust decision) to pick between file and in-memory; env `TDDY_REMOTE_SESSION_TOKEN` is used only when neither exists. This departs from #1242's "explicit `TDDY_REMOTE_*` env wins" for the token only.

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)
### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)

Raised 2026-12-19 (no code changed by the validator). WARNINGs should be fixed or recorded as TODO before wrap; INFOs are at the author's discretion.

1. **WARNING — sibling tests not hermetic to the new variable.** Tests that set `TDDY_REMOTE_SESSION_TOKEN` and assert on the wire token now read an inherited `TDDY_REMOTE_SESSION_TOKEN_FILE` first when run inside a tddy session. Add the variable to the cleared lists in `tddy-session-tool-client/tests/support/mod.rs:198`, `tests/session_token_renewal_acceptance.rs:146`, `tddy-tools/tests/session_tool_livekit_dispatch.rs` (`set_livekit_transport_env`), `tddy-tools/tests/approval_prompt_deny_paths.rs:15` (`ROUTE_VARS`), `tddy-tools/tests/relay_conversation_link_acceptance.rs:26`, and `.env_remove` it on the child in `tddy-tools-cli/tests/roster_before_tool_list_acceptance.rs:149,315`; also remove it in `session_token_file.rs::an_agent_with_expired_spawn_env` teardown.
2. **WARNING — the "fresher token" test never compares expiries.** `a_fresher_token_in_the_file_beats_an_older_in_memory_or_env_token` uses opaque strings, so `unverified_expiry` is `None` on both and the file wins by the tie rule. Add tests with real signed tokens: memory fresher than file → memory; expired file + valid memory → memory; garbage file + env → env.
3. **WARNING — polling in `cancelling_a_sessions_renewal_task_stops_future_rewrites`** (`agent_token_file_renewal.rs`, `sleep(15ms)` loop with 2 s deadline) breaks the repo's no-sleep/no-polling rule. Wait on the loop's effect through a channel or paused tokio time (`start_paused`, `advance`) instead.
4. **WARNING — a finished tmux agent without an exit hook keeps being renewed.** `cancelling_renewal_on_exit` returns `None` for `in_tmux && on_exit.is_none()`, so nothing cancels renewal when the agent exits; the loop then renews the token indefinitely until stop/delete. Bound it (cancel from the pane-exit/session-closed path) or record as a TODO.
5. **WARNING — coverage of "local CLI sessions" is partial.** Project-home mains (`project_home_launch.rs:226`, which also exports `TDDY_REMOTE_SESSION_TOKEN`) get no file and no renewal, nor does a live session after a daemon restart (tasks are in-memory; only an explicit resume re-arms). Both stay on the 24 h limit; record them in the narrowed `2026-11-28-orchestrator-dead-end-on-expired-token.md` or fix.
6. **WARNING — file token can shadow an explicit env token of another session.** The file is chosen over `TDDY_REMOTE_SESSION_TOKEN` without checking it was minted for `TDDY_REMOTE_SESSION_ID`; an inherited `TDDY_REMOTE_SESSION_TOKEN_FILE` (nested shells, scripts) silently overrides an explicitly set token. Consider ignoring a file whose claims' session differs, or documenting the precedence next to #1242's env-wins rule.
7. **INFO — unreadable file is silent.** `token_from_file` logs at `debug` and falls back to the (possibly expired) env token; if the daemon uid cannot be read by the agent uid (0600 file written by the daemon's `DiskFs`, agent run as another `os_user`), the 24 h failure returns with no visible cause. Log at `warn` once when the variable is set but unreadable. The writer-uid assumption (session dir is os_user-owned) is unverified by a test.
8. **INFO — `unverified_expiry` doc says "diagnostics only — never for a decision"** (`tddy-github/src/session_token_v2.rs:410`); it now chooses which token to send. Amend the doc comment.
9. **INFO — duplicated constants have no guard.** `SESSION_TOKEN_FILE_ENV` and `RENEWAL_MARGIN` live in two crates; add one test in `tddy-session-lifecycle` (depends on both) asserting equality. `"TDDY_REMOTE_SESSION_TOKEN"` is also a bare literal in `rearm_session_token_file_renewal`, which re-parses the env pairs just built — passing token and path directly would remove the string coupling.
10. **INFO — resume ordering.** `session_tool_env` writes the new file before `rearm` cancels the old task (`cancel_task` does not await the loop), so a mid-tick old loop can overwrite the fresh file with a token renewed from the older lineage (still valid, same TTL). Cancel before writing. On a failed resume the old renewal is already gone.
11. **INFO — code-issue records grew.** `resume.rs` +9 lines (579→588; plan promised a 1-line call — it is a 6-line block plus the `ResumedWiring.token_renewal` field), `opencode_cli_spawn.rs` +19 (535→554), `cli_agent_steps.rs` +13 (428→441, `session_tool_env` signature + `Result`), `resumed_wiring.rs` +21. Update the measurement history of `oversized-file-opencode-cli-spawn-resume.md`, `oversized-file-opencode-cli-spawn-harness-launch.md`, `complexity-opencode-cli-spawn-start-cli-harness-session.md` and `complexity-cli-agent-steps-wire-session-agent.md` at wrap; none is claimed by another PR.
12. **INFO — `tddy-github` added to `tddy-session-tool-client`** (workspace-internal, for `unverified_expiry`): confirm it does not pull the GitHub client stack into the thin CLI client's build.
### From @validate-tests (Test Quality)

Raised 2026-12-19 on head `42837b161` (static review; nothing run). Earlier validate-changes #1 (inherited `TDDY_REMOTE_SESSION_TOKEN_FILE`), #2 (opaque-token expiry comparison) and #3 (polling) are **fixed**: the cleared lists, the real-token expiry tests, `start_paused` + `advance` with no sleeps, and the constants-agree test are in place; `tddy-tools/tests/session_tool_livekit_dispatch.rs` clears every `TDDY_REMOTE_*` by prefix, so it needed no change.

1. **WARNING - behaviour with no test.** Nothing exercises `cancelling_renewal_on_exit` (cancels on agent exit; returned unchanged with no renewal; `None` for tmux without a hook), the `SessionTokenRenewal` drop guard (a failed start/resume ends the renewal - the point of `f0847922b`), `resume_session_token_file_renewal` (missing or blank file arms nothing; a present one re-arms), `arm_session_token_file_renewal` with no signer, `TokenRenewalStepOutcome::NotDue`, `Refused` for an unreadable token or one minted for another session, and the rewrite-failure retry in the loop. Add small behaviour tests in `tests/agent_token_file_renewal.rs` (a `TaskRegistry` plus a real `SessionTokens`, a tempdir, `start_paused`): `NotDue` for a fresh token; `Refused` for a foreign-session token; a dropped guard cancels its task; `cancelling_renewal_on_exit` runs the hook and cancels. Fix: the changeset's own Coverage row already lists missing-file fall-through and `NotDue` as In Progress.
2. **WARNING - vacuous tail in `cancelling_a_sessions_renewal_task_stops_future_rewrites`** (`agent_token_file_renewal.rs`, last block). The `JoinHandle` has already completed when the near-expiry file is put back, so "a cancelled renewal must not rewrite the file" cannot fail. Drop it, or assert before joining that no further rewrite happens after `cancel()` and one more `advance`.
3. **INFO - misleading name** `a_fresher_token_in_the_file_beats_an_older_in_memory_or_env_token` (`session_token_file.rs`) uses opaque tokens, so it pins the tie rule ("file wins on equal or unreadable expiry"), not freshness. Rename to `on_a_tie_the_file_token_beats_the_in_memory_and_env_tokens`.
4. **INFO - leaks in `session_token_file.rs`.** `an_agent_with_expired_spawn_env` sets `TDDY_REMOTE_SESSION_ID`/`_TOKEN`/`_DAEMON_*` and never restores them (only `SESSION_TOKEN_FILE_ENV` has a guard); safe only because the file is `#[serial]` and its own binary, and the `a_daemon_socket` unix socket path is never removed. Extend the guard to restore all of them and remove the socket on drop.
5. **INFO - `token_renewal_constants_agree.rs`** has empty When/Then comments; fold into one `// Then` over the tuple. It is a behaviour guard against drift, keep it.
6. **INFO - unaudited:** other suites that set `TDDY_REMOTE_SESSION_TOKEN` (`tddy-agent-backend/tests/*`, `tddy-daemon-rpc/tests/roster_stream_*`) assert on env construction, not on the client's token resolution, so they do not read the new variable; not re-checked by running.
### From @prod-ready (Production Readiness)

Raised 2026-12-19 on head `42837b161`. No mock code, dev fallbacks, `println!`/`eprintln!`, `TODO`/`FIXME`, `unwrap()` on a runtime path, or dead code in the diff; the token is never logged; `tddy-agent-launch/src/agent_token_renewal.rs` has no test-only branches.

1. **WARNING - a tmux agent without an exit hook is renewed until stop/delete** (`agent_token_renewal.rs:395`, `cancelling_renewal_on_exit` returns `None` for `in_tmux && on_exit.is_none()`; carries validate-changes #4). Bounded in practice by stop/delete and the token-file-gone check, but a finished pane keeps minting. Cancel from the pane-exit / session-closed path, or record a TODO in `docs/dev/todo/` before wrap.
2. **WARNING - uncovered "local CLI sessions" are not renewed** (carries #5): a daemon restart without a tmux re-attach, a machine that slept past expiry, and sessions whose launch signs no tokens. Narrow `docs/dev/todo/2026-11-28-orchestrator-dead-end-on-expired-token.md` at wrap rather than deleting it.
3. **WARNING - silent clock fallback** (`agent_token_renewal.rs:~148`): `SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()` yields `0` on a pre-epoch clock, and `expiry > 0 + margin` then returns `NotDue` forever, so renewal silently stops. AGENTS.md forbids unconsented fallbacks: log at `warn` and skip the check, or return the error.
4. **INFO - unreadable file now warns once per call, but the uid case is untested**: `token_from_file` (`session_token.rs:~51`) does now `warn!` on a read error (validate-changes #7 addressed), but a file written by the daemon uid and read by a different `os_user` still falls back to the expired env token with only that one line; the writer/reader-uid assumption is unverified by a test.
5. **INFO - stale token file after a failed launch.** The drop guard cancels the renewal, but the already-written `<session_dir>/agent-session-token` (0600) stays on disk with a valid token until its TTL; harmless (same-uid, session dir) but delete it on the failed path or note it.
6. **INFO - `cancel_session_token_file_renewal` does not await the loop** (`registry.cancel_task` cancels and returns); one in-flight tick can still rewrite after the next lineage writes its file (validate-changes #10, now mitigated by cancelling before writing). Cheap fix: await the cancelled tasks' handles.
7. **INFO - `tddy-session-tool-client` -> `tddy-github` edge** (`Cargo.toml:22`) pulls `reqwest` (rustls) into the thin CLI client for one function; if its build size matters, move `unverified_expiry` to a smaller crate. Not blocking.
### From @analyze-clean-code (Code Quality)

Measured 2026-12-19 on head `42837b161` over functions this PR added or grew (line counts include doc comments; the 500-line file gate is excluded).

**Score: 6.5 / 10.** The new module is small, documented and cohesive; the score is held down by the eight-argument loop function, an unnecessary spawn-inside-a-task, and growth of already-oversized functions.

1. **WARNING - `spawn_session_token_file_renewal`** (`agent_token_renewal.rs:123`, ~75 body lines, 8 params under `#[allow(clippy::too_many_arguments)]`, nesting 5: `spawn` > `loop` > `match` > arm > `log`). Take a `RenewalLoop { fs, tokens, session_id, token_file, initial_token }` (that struct is `RenewalTask` already) plus `RenewalTiming { check_interval, margin }`, and split the loop body into `check_once(&mut self, now) -> ControlFlow<()>`. Removes the `allow` and the 28-line `match`.
2. **WARNING - `RenewalTask::run` spawns the loop in a second `tokio::spawn` and awaits its `JoinHandle`** (`agent_token_renewal.rs:~233`): a task inside a task, with an abnormal-end branch for a panic the registry already reports. Run the loop inline in `run` and return its status; `spawn_session_token_file_renewal` then needs no `JoinHandle` and the tests await the loop directly.
3. **WARNING - params > 5:** `run_agent_token_renewal_step` (7, `:76`), `arm_session_token_file_renewal` (6, `:310`), `session_tool_env` (6, `cli_agent_steps.rs:~292`, was 4). Group `fs`+`session_dir` into one `TokenFile` value (`path`, `fs`) used by write, step, resume and arm.
4. **WARNING - functions this PR grew that were already over budget:** `start_cli_harness_session` (`opencode_cli_spawn.rs:63`, ~480 lines, +19), `resume_cli_harness_session` (`opencode_cli_spawn/resume.rs:295`, ~265 lines, +9), `resumed_session_wiring` (`cli_agent_steps/resumed_wiring.rs:54`, ~185 lines, +27, and now cancel/arm/write in sequence), `wire_session_agent` (`cli_agent_steps.rs:126`, ~125 lines, +13). Each gained a 6-line renewal block that the same pair (`cancel_...` + `arm_...`) repeats in start and resume; one `begin_session_token_renewal(registry, fs, tokens, id, dir, token) -> Option<SessionTokenRenewal>` that cancels first and arms would halve the call sites. Update the four code-issue records' measurement history at wrap (validate-changes #11).
5. **INFO - obscure idiom:** `arm_session_token_file_renewal(..).await.into_iter().for_each(SessionTokenRenewal::keep_running)` (`agent_token_renewal.rs:~381`, `opencode_cli_spawn.rs:~482`, `resume.rs:~553`) is `if let Some(r) = ... { r.keep_running() }` spelled indirectly; use `if let`.
6. **INFO - duplication:** the `(SESSION_TOKEN_FILE_ENV, path)` pair is built in `session_token_file_env` (`:206`) and again by hand in `project_home_launch.rs:~233`; the reading side's `SESSION_TOKEN_FILE_ENV` and `RENEWAL_MARGIN` are duplicated across `tddy-agent-launch` and `tddy-session-tool-client` (guarded by `token_renewal_constants_agree.rs`, acceptable). `write_session_token_file` and the `write_atomic` call in `run_agent_token_renewal_step` repeat the same atomic-0600 write with different error text; have the step call `write_session_token_file`'s core.
7. **INFO - magic values:** `RENEWAL_CHECK_INTERVAL` (15 min) and `RENEWAL_MARGIN` are named; the `"the session token ..."` refusal strings are free text matched nowhere. No naming problems; `session_token_file_env` returns a name/value tuple - a small `EnvPair` type would read better.
### From @refactor (Completed Refactorings)

## Validation Results

**Validated**: 2026-12-19 by `/validate-changes` on head `f0847922b` (4 commits over `origin/master`; stack/leak gate passed — standalone, base `master`). Builds, scoped tests and clippy were run by the orchestrator on this exact code (green except the pre-existing unused import `tddy-session-activity/src/session_deletion.rs:10`, not this PR's); not re-run here.
**Snapshot mode: full (off)**

### Risk summary

Critical 0 · Warning 6 · Info 6 (details under `### From @validate-changes`).

### Per-file results

| File | Result |
|---|---|
| `tddy-agent-launch/src/agent_token_renewal.rs` (new, 375) | ✅ atomic `0600` writes via `Fs::write_atomic`; no token in logs/errors; expired never revived; ⚠️ #4 (tmux no-hook), #7, #9 |
| `tddy-agent-launch/src/cli_agent_steps.rs`, `cli_agent_steps/resumed_wiring.rs` | ✅ one helper called from `session_tool_env`; ⚠️ #10 ordering; INFO #11 growth |
| `tddy-agent-launch/src/opencode_cli_spawn.rs`, `opencode_cli_spawn/resume.rs`, `session_start.rs`, `cli_branch_starts.rs` | ✅ guard/`keep_running` wiring correct; INFO #11 (resume.rs is a 6-line block, not 1 line) |
| `tddy-agent-launch/src/terminate_task.rs` | ✅ cancel precedes termination spawn |
| `tddy-agent-launch/src/lib.rs`, `Cargo.toml`, `Cargo.lock` | ✅ acyclic workspace edge `tddy-daemon-auth` |
| `tddy-session-split/src/split_ports.rs` | ✅ accessor only |
| `tddy-session-tool-client/src/session_token.rs`, `Cargo.toml` | ⚠️ #6 precedence, #7 silent fallback, #8 doc, #12 dep |
| `tddy-tools/src/server.rs` | ✅ test-guard list only |
| `tests/agent_token_file_renewal.rs` | ✅ tempdir/real tokens, hermetic; ⚠️ #3 polling; no `NotDue` test |
| `tests/session_token_file.rs` | ⚠️ #2 opaque tokens; sets env without restoring (serial) |
| `tddy-session-lifecycle/tests/*` | ✅ hermetic (tempdir home), pins path, `0600`, token equality, resume refresh |
| Sibling pre-existing tests (tool-client, tddy-tools, tddy-tools-cli) | ⚠️ #1 inherit `TDDY_REMOTE_SESSION_TOKEN_FILE` |
| `docs/dev/1-WIP/*` | ✅ |

### Wrap-stage validation (head `42837b161`, static review only; nothing built or run)

| Step | Result |
|---|---|
| `/validate-tests` | Critical 0, Warning 2, Info 4 (see `### From @validate-tests`). Hermeticity, no-sleep and real-token expiry gaps from validate-changes are fixed; the remaining gap is tests for `cancelling_renewal_on_exit`, the drop guard, resume re-arm, `NotDue`/`Refused`. |
| `/validate-prod-ready` | Critical 0, Warning 3, Info 4 (see `### From @prod-ready`): tmux no-hook renewal, uncovered session kinds (record in the narrowed TODO), pre-epoch clock fallback. |
| `/analyze-clean-code` | 6.5 / 10, Warning 4, Info 3 (see `### From @analyze-clean-code`): 8-param loop function, spawn-in-task, grown oversized start/resume functions. |

### Security

Token file is `0600`, written atomically (unique swap file + rename), inside `<session_dir>` — never the git worktree, never argv, not in the session pointer; log lines carry session id/path/expiry only. Same-uid read assumption unverified (#7). No `hook_token` minting, no git-ssh, no operator notification (Boundaries respected).

### Stack boundary (standalone)

Responsibility delivered (no stubs; `grep TODO(n2)` empty); Dependencies none; Boundaries clean; diff contains only this PR's 22 files; no deletions. The `2026-11-28-orchestrator-dead-end-on-expired-token.md` TODO is still accurate for gap #2; gap #1 is closed only for sessions that are resumed (and for live tmux resume), not for project-home mains, a daemon restart, or a machine that slept past expiry without a resume — narrow it on wrap with those three left open.

### Changeset sync

| Item | Old | Actual | Updated |
|---|---|---|---|
| Token-file lookup (`resolve_current_session_token`) | 🔲 | implemented | ✅ Complete |
| `SplitSessions::session_tokens_cloned` | 🔲 | implemented | ✅ Complete |
| `agent_token_renewal` module (write / step / loop) | 🔲 | implemented | ✅ Complete |
| Start/resume wiring + env export | 🔲 | implemented | ✅ Complete |
| Acceptance tests (7) | 🔲 | present, green | ✅ Complete |
| Coverage: missing-file fall-through, `NotDue`, env-only behaviour | 🔲 | code present, no dedicated test | ⚠️ In Progress |
| Package docs / TODO narrowing | 🔲 | not yet | 🔲 Not Started (wrap) |
| Registry task, `SessionTokenRenewal` guard, `cancel_session_token_file_renewal`, exit-hook cancel | - | in code, not in plan | 🆕 Added |
| `CliSessionStart.session_tokens`, `REMOTE_ROUTE_VARS`, `tddy-daemon-auth`/`tddy-github` deps | - | in code, not in plan | 🆕 Added |
| Two extra renewal tests (file-gone, per-session cancel) | - | present | 🆕 Added |

## TODO

- [x] Record initial discovery (`2026-12-15-orch-cli-token-renewal-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (auto-approved by operator on 2026-12-15)
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p ...` per package) — verify 100% pass
- [x] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p ... -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## References

- PRD: [2026-12-15-orch-cli-token-renewal-prd.md](./2026-12-15-orch-cli-token-renewal-prd.md)
- Background changeset: [2026-11-28-agent-session-token-renewal.md](../changesets/2026-11-28-agent-session-token-renewal.md)
- Related TODO: [2026-11-28-orchestrator-dead-end-on-expired-token.md](../todo/2026-11-28-orchestrator-dead-end-on-expired-token.md)
