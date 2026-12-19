# Changeset: A forward timeout names the daemon that did not answer; project-home caller confirmation asks the owner first, on a shorter deadline

**Date**: 2026-12-19
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — two crates (tddy-daemon-kernel, tddy-daemon-rpc); concurrency (first-confirmation-wins under a deadline); a user-visible error text other suites may assert
**Snapshot mode:** full
**PR:** [#1259](https://github.com/uppin/tddy-coder/pull/1259) · branch `feature/deaf-peer/forward-blame` · base `master`

## Initial Discovery

See [`2026-12-19-deaf-peer-forward-blame-initial-discovery.md`](./2026-12-19-deaf-peer-forward-blame-initial-discovery.md).

## Prerequisites

- [`packages/tddy-daemon-rpc/docs/code-issues/oversized-file-exec-tool-ports.md`](../../packages/tddy-daemon-rpc/docs/code-issues/oversized-file-exec-tool-ports.md) — **during**: `ports.rs` (508 lines) grows by at most 2 lines: both ExecuteTool handlers read `request.metadata().sender_identity` before `into_inner()` drops it (found in pass 2) and pass it on.
- `project_home_remote.rs` is 475 lines — the rewritten confirmation goes in a **new module** `exec_tool/home_caller_confirmation.rs`; the old `ask_every_peer_for_sessions` / `home_caller_confirmed_at_owner` are deleted, so the file shrinks.
- [2026-10-26-forwarded-conversation-spawner-is-refused-the-start-tools.md](../todo/2026-10-26-forwarded-conversation-spawner-is-refused-the-start-tools.md) — **reference**: its `TODO(start-parity)` comment moves with the confirmation, unchanged.

## Related documentation

- PRD: [`docs/ft/daemon/1-WIP/PRD-2026-12-19-deaf-peer-forward-blame.md`](../../ft/daemon/1-WIP/PRD-2026-12-19-deaf-peer-forward-blame.md)

## Responsibility

- `tddy-daemon-kernel`: `peer_forward_deadline_status` text → `forwarding {service}/{method} to daemon {peer}: no answer within {N} s` (and its test).
- `tddy-daemon-rpc`: new module `exec_tool/home_caller_confirmation.rs`:
  - `trait SessionsAsker` — `async fn list_sessions(&self, peer: &str) -> Result<Option<ListSessionsResponse>, Status>` (the production impl is `PeerRouting::rpc_served_by_peer`).
  - `confirm_home_caller(asker, session_id, forwarded_by: Option<&str>, peers: &[String], within: Duration) -> Result<ConfirmedCaller, Status>`.
  - `confirmation_deadline(forward_timeout) -> Duration` (half).
  - `forwarding_daemon(metadata: &RequestMetadata) -> Option<String>` — strips the reserved `daemon-` prefix from the sender identity.
- `serve_project_home_for_caller_held_elsewhere` takes the forwarding daemon hint and calls `confirm_home_caller`.

## Boundaries

- Does not change the forward deadline itself, nor how the watcher records a timeout (n4).
- Does not cache owners across calls (operator chose hint + concurrent fallback, 2026-12-19).
- Does not touch the serve loop (n2).

## Placement

**Streak:** `#deaf-peer` — n3 of 5
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it. Shares `tddy-daemon-kernel/src/peer_forwarding.rs` with n4 (different hunks): whichever merges second rebases.

## Dependencies

None — this node depends on no other node of the streak.

## Draft PR contract

The first push publishes the `home_caller_confirmation` module surface (bodies `TODO(forward-blame)`),
the new deadline text pinned by the updated kernel test, and the failing tests below.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — confirmation tests use an in-memory `SessionsAsker` on paused time
**Concurrent with:** n1 (#1257), n2 (#1258), n4
**Blocks:** nothing

    n1 ⇒ n5      (n2, n3, n4: standalone)

## Scope

- [ ] Timeout text "no answer within N s", naming the daemon
- [ ] Confirmation: forwarding daemon first, then all peers concurrently, first confirmation wins
- [ ] Confirmation deadline = half the forward timeout; refusal names silent daemons
- [ ] Every suite asserting the old text updated

## Technical changes

### State A

`home_caller_confirmed_at_owner` awaits per-peer `ListSessions` handles in order, each bounded only
by the 30 s forward deadline.

### State B

`confirm_home_caller` asks `forwarded_by` first (bounded by the confirmation deadline), then all the
rest concurrently (`FuturesUnordered`/`JoinSet`), returning on the first row whose
`daemon_instance_id` is the peer that reported it; at the deadline the refusal lists the daemons
that never answered.

### Delta

| Package | Change |
|---|---|
| tddy-daemon-kernel | `peer_forwarding.rs` text; `tests/common_room_forwarding.rs` |
| tddy-daemon-rpc | new `exec_tool/home_caller_confirmation.rs` (+ tests); `project_home_remote.rs` shrinks; `ports.rs` call sites pass the hint |

## Acceptance tests

| Test | File | Validates |
|---|---|---|
| `a_peer_that_does_not_answer_within_the_deadline_is_reported_as_timed_out` (updated text) | `packages/tddy-daemon-kernel/tests/common_room_forwarding.rs` | "no answer within 7 s", names the daemon |
| `the_forwarding_daemon_is_asked_first_and_alone_when_it_confirms_the_caller` | `packages/tddy-daemon-rpc/src/exec_tool/home_caller_confirmation/tests.rs` | owner-first |
| `a_silent_peer_does_not_delay_the_confirmation_another_peer_gives` | same | concurrent, first wins |
| `confirmation_gives_up_at_half_the_forward_deadline_and_names_the_daemons_that_did_not_answer` | same | deadline + blame |
| `a_forwarding_daemon_that_does_not_list_the_caller_leads_to_asking_every_peer` | same | consented fallback |
| `a_row_a_peer_reports_for_another_daemon_is_not_believed` | same | authority rule kept |
| `the_forwarding_daemon_is_read_from_the_senders_rpc_identity` | same | `daemon-` prefix strip |

## TODO

- [x] Record initial discovery (`2026-12-19-deaf-peer-forward-blame-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Decisions & trade-offs

- **Hint + concurrent fallback** (operator 2026-12-19). The sender identity is written by the sender, so it only decides *who is asked first*; belief still comes from the owner's own row.
- **Half the forward timeout**: the caller's deadline is the caller's config, unknown here; this daemon's own forward timeout is the best proxy (both default to 30 s).

## Red state (contract commit)

Scoped local run, 2026-12-19. 6e approved by the operator's standing instruction ("finish the remaining ones with auto-approve", 2026-12-19).

| Test | Red reason |
|---|---|
| `tddy-daemon-kernel` `common_room_forwarding::a_peer_that_does_not_answer_within_the_deadline_is_reported_as_timed_out` | old text "timed out after 7s: the peer is in the common room …" (14 other tests in the file pass) |
| `tddy-daemon-rpc` `exec_tool::home_caller_confirmation::tests::*` (6) | `confirmation_deadline` / `forwarding_daemon` unimplemented |

`cargo clippy -p tddy-daemon-rpc -p tddy-daemon-kernel --all-targets`: no warning in this node's files; `-D warnings` stops on the pre-existing macOS-only `tddy-session-activity/src/session_deletion.rs:10` unused import (not this change; CI does not flag it). `cargo fmt --all --check` clean. tokio `test-util` added to tddy-daemon-rpc's dev-deps for paused time.

## Green steps

1. `peer_forward_deadline_status` (`tddy-daemon-kernel/src/peer_forwarding.rs`): `"forwarding {service}/{method} to daemon {peer_id}: no answer within {} s"`. → kernel test passes; grep the workspace for the old wording (`RPC participant did not answer`, `timed out after`) in tests/docs that quote this status and update them (the `tddy-session-activity` `DisconnectReason` doc comment quotes it).
2. `confirmation_deadline` = `forward_timeout / 2` (≥ 1 s).
3. `forwarding_daemon`: `sender_identity.strip_prefix(tddy_service::RESERVED_DAEMON_IDENTITY_PREFIX)`, non-empty.
4. `confirm_home_caller`: under one `tokio::time::timeout_at(start + within, …)`: if `forwarded_by` is among `peers`, ask it alone first; accept only a row with `session_id == session_id && daemon_instance_id == asked peer`; otherwise ask every remaining peer at once (`tokio::task::JoinSet`, `Arc<dyn SessionsAsker>`), return the first confirming row, track which peers answered; at the deadline (or when all answered with no confirmation) `PERMISSION_DENIED` "tool … is refused: no daemon confirms session … as a project-home session; no answer within N s from: a, b". (The refusal needs the tool name — pass it in or let the caller wrap the message.) → 6 tests pass.
5. `project_home_remote.rs`: delete `ask_every_peer_for_sessions` + `home_caller_confirmed_at_owner`; `serve_project_home_for_caller_held_elsewhere(req, forwarded_by: Option<&str>)` calls `confirm_home_caller` with a `SessionsAsker` over `PeerRouting::rpc_served_by_peer` (`ListSessionsRequest { session_token, include_peers: false }`), `other_hosts(..)`, and `confirmation_deadline(self.config.peer_forward_timeout())`; move the `TODO(start-parity)` comment with it. Remove the `#[allow(dead_code)]` + TODO on the module declaration in `exec_tool.rs`.
6. `ports.rs` (unary + stream ExecuteTool): `let forwarded_by = forwarding_daemon(request.metadata());` before `into_inner()`; pass `forwarded_by.as_deref()`. ≤ 2 net lines (recorded oversized file).
7. Scoped gates: `./test -p tddy-daemon-kernel`, `cargo test -p tddy-daemon-rpc --lib home_caller_confirmation` + the project-home suites in `tddy-daemon-rpc/tests` that exercise forwarded callers; push and read CI.
8. Wrap: feature doc `docs/ft/daemon/project-concept.md` § Project-home tools (owner-first, concurrent, deadline) and `livekit-peer-discovery.md` (new timeout text).

## Technical debt & production readiness

## Validation results
