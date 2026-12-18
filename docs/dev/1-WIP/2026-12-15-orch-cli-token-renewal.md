# Changeset: Renew Active Local CLI Session Tokens on Disk for `tddy-tools`

**Date**: 2026-12-15
**PR**: [#1249](https://github.com/uppin/tddy-coder/pull/1249)
**Status**: 🚧 In Progress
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
- [ ] **Implementation**: Complete token-file lookup, daemon-side renewal task, and start/resume wiring
- [ ] **Testing**: All acceptance and unit/integration tests passing
- [ ] **Integration**: Scoped package test suites passing
- [ ] **Technical Debt**: Production readiness gaps addressed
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

- [ ] Happy path: daemon renews token file before 6 h margin; short-lived CLI call succeeds past original spawn token expiry.
- [ ] Resume refresh: resuming overwrites `<session_dir>/agent-session-token` with a freshly minted token.
- [ ] Error scenarios: expired token is not revived; missing/empty file falls through cleanly or fails explicitly without fabricating a token; file permissions are `0600`.
- [ ] Edge cases: token with > 6 h remaining is not needlessly renewed; cancellation stops background renewal loop; sessions without `TDDY_REMOTE_SESSION_TOKEN_FILE` keep existing env/in-memory behavior.

## Acceptance Tests

### `tddy-session-tool-client`
- [ ] **Acceptance**: `a_tool_call_reads_the_renewed_token_from_the_token_file_past_the_spawn_tokens_expiry` (`packages/tddy-session-tool-client/tests/session_token_file.rs`)
- [ ] **Acceptance**: `a_fresher_token_in_the_file_beats_an_older_in_memory_or_env_token` (`packages/tddy-session-tool-client/tests/session_token_file.rs`)

### `tddy-agent-launch`
- [ ] **Acceptance**: `write_session_token_file_writes_an_owner_only_file_in_the_session_directory` (`packages/tddy-agent-launch/tests/agent_token_file_renewal.rs`)
- [ ] **Acceptance**: `daemon_renewal_rewrites_the_owner_only_token_file_before_the_six_hour_margin` (`packages/tddy-agent-launch/tests/agent_token_file_renewal.rs`)
- [ ] **Acceptance**: `daemon_renewal_never_revives_an_already_expired_token` (`packages/tddy-agent-launch/tests/agent_token_file_renewal.rs`)
- [ ] **Acceptance**: `cancelling_a_sessions_renewal_task_stops_future_rewrites` (`packages/tddy-agent-launch/tests/agent_token_file_renewal.rs`)

### `tddy-session-lifecycle`
- [ ] **Acceptance**: `an_ordinary_sessions_agent_gets_an_owner_only_token_file_refreshed_on_resume` (`packages/tddy-session-lifecycle/tests/session_tool_env_acceptance.rs`)

## Technical Debt & Production Readiness

*(Populated during development)*

## Decisions & Trade-offs

- **Owner-only file `<session_dir>/agent-session-token` (operator-confirmed 2026-12-15)**: lives beside `.session.yaml` and `agent-system-prompt.md` (already `os_user`-owned, never in the git worktree, automatically removed on session delete, stable path across start/reattach/resume).
- **Daemon-side renewal via `SessionTokens::renew_agent`**: works even for unmanaged CLI sessions that run no `tddy-tools --mcp` and even if no `tddy-tools` CLI command runs for 20+ hours; preserves the rule that `hook_token` never mints tokens and expired tokens are never revived.

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)
### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)
### From @refactor (Completed Refactorings)

## Validation Results

*(Populated during validation)*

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
- [ ] Validate changes (/validate-changes)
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
