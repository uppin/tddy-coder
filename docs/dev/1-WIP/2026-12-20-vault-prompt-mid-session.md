# Changeset: An agent's GitHub calls and the work-queue git tools wait for a locked vault's passphrase

**Date**: 2026-12-20
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — three crates (tddy-agent-launch, tddy-daemon-rpc, tddy-service) with a restructure prerequisite inside tddy-daemon-rpc; async gates in front of sync `spawn_blocking` work; a two-daemon end-to-end test
**Snapshot mode:** full

## Initial Discovery

See [`2026-12-20-vault-prompt-mid-session-initial-discovery.md`](./2026-12-20-vault-prompt-mid-session-initial-discovery.md).

## Prerequisites

- **Restructure prerequisite (own commit, before green, implements nothing)** — operator 2026-12-20:
  `packages/tddy-daemon-rpc/docs/code-issues/oversized-file-work-queue-tools.md` (527–529 production
  lines, restructure required) — move `DaemonStackTools` and its impls out of
  `exec_tool/work_queue_tools.rs` into `exec_tool/work_queue_tools/stack_tools.rs` with the restructure
  engine (`code-restructuring`, a `plan.jsonl`); a refused move is asked about first. ✅ **RESOLVED HERE**
  if the file ends under 500 production lines; otherwise narrowed.
- [2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md](../todo/2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md) — **during**: its blocker (no seam in the oversized file) is removed by the restructure; this node does not change the schedule's key behaviour (a schedule never prompts). Its stale `Claimed by: #1193` is stripped here.
- [2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md](../todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md) — **reference**: stale `#1193` claim stripped; remaining gap unchanged.
- [2026-12-19-pre-existing-sessions-have-no-hook-token-for-git-ssh.md](../todo/2026-12-19-pre-existing-sessions-have-no-hook-token-for-git-ssh.md) — **during**: the same limit applies to a pre-existing session's `github-token` call; stated in the feature doc.
- [2026-12-10-agent-git-key-grew-two-over-budget-files.md](../todo/2026-12-10-agent-git-key-grew-two-over-budget-files.md) — **during**: `tddy-toolcall/src/listener.rs` (868 prod) is not touched; the handler change is inside `tddy-agent-launch`.
- `session_acting_identity.rs` (753, no record) — the vault settle for `github-token` goes in a **new module** `session_vault_settle.rs`; the handler gains one field and one call.
- `packages/tddy-agent-launch/docs/code-issues/complexity-svc-resume-session-resume-session-at-session-coordinate.md` — **during**: the resume gate is one call into the n3 module.

## Related documentation

- PRD: [`docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-mid-session.md`](../../ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-mid-session.md)
- Feature: [session-auth.md](../../ft/daemon/session-auth.md), [clone-ssh-passphrase.md](../../ft/daemon/clone-ssh-passphrase.md), [project-concept.md](../../ft/daemon/project-concept.md)

## Responsibility

- `tddy-accounts`: `VaultOperation` gains `AgentGithub`, `WorkItemGit`, `WorkQueue`, `Resume`.
- `tddy-service` protos: the matching `HostPromptOperation` / `PassphraseOperation` values.
- `tddy-agent-launch`:
  - new `session_vault_settle.rs`: settle the owner's vault `MidSession` (600 s) with the session id in
    the prompt; used by `SessionGithubCredential::github_token`, which also **re-resolves** an identity
    pinned `Refused` because the vault was locked once the vault is open;
  - resume paths (`svc_resume_session.rs`, `opencode_cli_spawn/resume.rs`,
    `svc_resume_sandboxed_cli_harness_session.rs`) settle the vault before resolving the account
    (`VaultOperation::Resume`, `AtStart` wait).
- `tddy-daemon-rpc`: async pre-gate before `run_blocking` in the work-item git tools (`git_work.rs`
  token closures) and in `DaemonStackTools` (after the restructure), asking the calling session's owner
  `MidSession`; background callers (trunk watch, PR status, schedules) keep `FailFast`.
- End-to-end acceptance across two daemons.

## Boundaries

- Does not change the start gate (n3), the store or peer relay (n2, n4).
- Does not make any background read prompt (operator 2026-12-20).
- Does not fix the pre-existing-session hook-token limit.

## Placement

**Streak:** `#vault-prompt` — n5 of 5
**Unit:** stack `loopback-secret-transport` — position 5 of 5 (n1 · n2 · n3 · n4 · **n5**)
**Base:** `feature/vault-prompt/peer-prompt-relay` (n4)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** consumes n3's `settle_vault` and vault asker; its end-to-end test answers a peer's vault prompt through n4's relay.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n3` vault-unlock-gate | `settle_vault`, `VaultPrompting`, `VaultPassphraseAsker` + its askpass impl, `VaultOperation`, `open_from_prompt`, the shared throttle, the start gate | every gate here calls `settle_vault`; adds `VaultOperation` variants | change the gate's tries, refusals or throttle |
| `n4` peer-prompt-relay | peers' prompts in the store, encrypted forwarded answers | the end-to-end test answers the peer's vault prompt from the local store | change following, encryption or pinning |
| `n2`, `n1` | the store, the locality rule | inherited | — |

## Draft PR contract

Commit 2 is preceded by the restructure-prerequisite commit (its recorded green baseline). The contract
commit publishes `session_vault_settle.rs`, the new `VaultOperation` variants and proto values, the
pre-gate signatures in tddy-daemon-rpc (bodies `TODO(mid-session-vault-unlock)`), and the failing
tests below.

## Green wave

**Wave:** 4 of 4
**Greenable independently:** no — needs n3's gate behaviour and n4's peer relay
**Concurrent with:** none
**Blocks:** nothing (the sweep node, if any, follows)

    n1 ⇒ n2 ⇒ n3, n4      n3 ⇒ n5      n4 ⇒ n5

## Affected packages

[`tddy-accounts`](../../packages/tddy-accounts/), [`tddy-service`](../../packages/tddy-service/),
[`tddy-agent-launch`](../../packages/tddy-agent-launch/), [`tddy-daemon-rpc`](../../packages/tddy-daemon-rpc/),
[`tddy-session-lifecycle`](../../packages/tddy-session-lifecycle/) (background-never-prompts test)

## Summary

A running session's interactive vault reads — its agent's `github-token`, the work-item git tools, the
work-queue tools, a resume — ask for a locked vault's passphrase and wait; background reads never do.

## Scope

- [x] Restructure prerequisite: `DaemonStackTools` out of `work_queue_tools.rs`
- [x] `github-token` settles + re-resolves a Refused-because-locked identity
- [x] Work-item git tools and work-queue tools pre-gate
- [x] Resume gate
- [x] Background paths stay FailFast (tested)
- [ ] Two-daemon end-to-end (test written; green runs it on CI)

## Technical changes

### State A

`SessionGithubCredential::github_token` repeats a `Refused` pin; the git tools' token closures run sync
under `run_blocking` and fail on Locked; `DaemonStackTools` lives in a 527-line file.

### State B

Each interactive path awaits `settle_vault` (MidSession, session id) before its sync work; the
github-token handler re-resolves after an unlock.

### Delta

| Package | Change |
|---|---|
| tddy-accounts | `VaultOperation` variants |
| tddy-service | operation enum values |
| tddy-agent-launch | `session_vault_settle.rs`; one field + call in `session_acting_identity.rs`; resume calls |
| tddy-daemon-rpc | `work_queue_tools/stack_tools.rs` (moved); pre-gates in `work_item_git_tools` and stack tools |

### Restructure prerequisite — the plan (pass 2), as executed

`DaemonStackTools` is constructed in `work_queue_tools.rs` by
`ExecToolRpcHandler::work_queue_tool_port`, and its private fields are read by the child modules
`group_ops`, `queue_legs`, `group_stack_sync`, `group_status`, `item_file_ops` and `pr_watch_sync`.
The moves were made by `tddy-tools restructure`, never by hand, as two plans, each committed on its own:

1. **Plan A** (`666e29036f`): `move_item` `DaemonStackTools`, `name: "stack_tools"`,
   `to: crate::exec_tool::work_queue_tools`, `reexport: "none"`. The engine made the fields
   `pub(super)` from `stack_tools`, which reaches the same modules as the private fields did from
   `work_queue_tools` (that module and its descendants), so nothing was widened in effect.
2. **Plan B** (`0815594098`): `move_item` `<DaemonStackTools as WorkQueueToolPort>` and
   `move_impl_members` `ExecToolRpcHandler::work_queue_tool_port` into `…::work_queue_tools::stack_tools`
   (a new `impl ExecToolRpcHandler` there).

**Changed from the planned intents.** The planned `reparent_module` of the six child modules was
dropped. After plan A the fields are visible to those modules where they are, so moving them would
have taken out only their one-line `mod` declarations. The engine also refused the `group_ops` move:
`group_status.rs` names `group_ops` inside a nested `use` group (the engine's documented limit), so
moving it would have needed a hand edit. Plan A had to stand alone: `check --deep` resolves every
operation against the tree as it is, so an operation that fills the module plan A creates is refused
until plan A has landed.

**Outcome.** `work_queue_tools.rs` went from 527 to 347 lines and `stack_tools.rs` is 201.
`restructure verify --against HEAD` accounts for every statement. After plan A it reported one
statement as reflowed: the `terminals` field, which rustfmt split over two lines once `pub(super)` was
added; no token was lost. Each apply's compile gate passed, and nothing was edited by hand. This
resolves `oversized-file-work-queue-tools.md` (527–529 → 347); the record is deleted at wrap, with
this measurement recorded in the change history.

**Every step needs the build slot** (rust-analyzer over the workspace, then cargo), so it runs only
once the orchestrator grants that slot.

**Green baseline (recorded 2026-12-20, base 55509bec62, before any plan):** `./test -p tddy-daemon-rpc`
ran 146 suites, with 925 passed and 12 failed. These 12 tests fail before any move, and the run after
the plan must fail exactly these (by name, for the same reasons). Nine are the macOS jail/seatbelt and
remote-codebase relay suites; the other three are the roster stream and two `delete_worktree` guards:

- `remote_codebase_clone_placement_acceptance`: `a_diff_asked_through_the_relay_is_answered_with_the_conversations_change_from_the_codebase_host`, `a_pull_asked_through_the_relay_brings_the_conversations_change_into_the_codebase_worktree`
- `roster_stream_over_daemon_http_integration`: `the_roster_stream_over_daemon_http_yields_the_roster_the_daemon_holds`
- `sandboxed_codebase_lifecycle_exec_tool_acceptance`: `resuming_a_sandboxed_codebase_session_re_provisions_its_jail`
- `sandboxed_codebase_placement_exec_tool_acceptance`: `a_sandboxed_codebase_sessions_tool_call_is_refused_when_its_jail_is_gone`, `a_sandboxed_codebase_sessions_tool_call_is_served_by_its_jail`
- `sandboxed_codebase_seatbelt_acceptance`: `a_read_outside_the_checkout_is_refused_by_the_tool_engines_path_containment`, `a_shell_cannot_reach_outside_the_checkout_either`, `a_shell_from_a_jailed_codebase_session_runs_with_the_checkout_as_its_cwd`, `a_write_from_a_jailed_codebase_session_lands_inside_the_checkout`
- `worktree_tools_acceptance`: `delete_worktree_refuses_a_per_session_home_worktree_of_the_project`, `delete_worktree_refuses_the_home_worktree`

## Testing plan

Acceptance over a real `SessionVaults` + registry with answers through the store's registry API; the
github-token path through the real toolcall handler; daemon-rpc tool tests in the style of
`work_item_git_tools_acceptance.rs`; background-never-prompts tests by asserting the registry stays
empty; the end-to-end test with two in-process daemons on the scripted in-memory forward (as
`relay_peer_forwarding_acceptance.rs` builds them).

## Acceptance tests

Contract stage (pass 2). Each test is red for the reason named; a later todo it reaches once an earlier
node is green is named too.

| Test | File:line | Validates | Red at (contract) |
|---|---|---|---|
| `an_agents_github_token_on_a_locked_vault_raises_one_prompt_naming_the_session` | `packages/tddy-agent-launch/tests/session_github_token_vault_unlock_acceptance.rs:292` | one prompt, `VAULT_AGENT_GITHUB`, the session, owner + daemon in its subject; call still waiting | n5 `with_vault_settle` todo |
| `the_github_token_is_returned_once_the_vault_is_unlocked` | same `:329` | the answer opens the vault, the call returns the token | same |
| `a_session_started_on_a_locked_vault_recovers_after_the_unlock` | same `:358` | the Refused-because-locked pin is re-resolved | same |
| `cancel_decline_or_expiry_fails_the_call_naming_the_vault_and_the_daemon` | same `:375` | a dropped call withdraws its prompt; a decline fails at once, naming vault + daemon, no secret | same |
| `an_unanswered_prompt_fails_the_call_when_its_mid_session_wait_ends` | same `:422` | exactly the 600 s mid-session wait (paused clock) | same |
| `concurrent_calls_on_a_locked_vault_share_one_prompt_and_one_wrong_answer_counts_once` | same `:448` | **coalescing** (orchestrator 6e): three concurrent calls of one owner (two from one session, one from another) share one prompt; one wrong answer counts once against the backoff (`UnlockThrottle::allow` still open); the single right answer releases all three; only two prompts ever issued | n5 `with_vault_settle` todo |
| `a_resume_on_a_locked_vault_asks_before_resolving_its_account` | `packages/tddy-agent-launch/tests/resume_vault_unlock_acceptance.rs:192` | `VAULT_RESUME`, the at-start wait, account resolves after | n2 store todo, then n5 `before_resume` |
| `a_start_forwarded_to_a_peer_with_a_locked_vault_is_unlocked_from_the_local_store` | `packages/tddy-agent-launch/tests/peer_vault_unlock_end_to_end_acceptance.rs:390` | peer start gate + later agent `github-token`, both answered from the serving daemon's store | n4 `HostKeyPins::open` todo |
| `a_work_item_git_tool_waits_for_the_vault_and_then_proceeds` | `packages/tddy-daemon-rpc/tests/work_item_git_tools_acceptance.rs:1692` | `work_item_merge` asks (`VAULT_WORK_ITEM_GIT`, main's session), then merges as the vault account | n2 store todo, then no prompt raised |
| `a_work_queue_tool_waits_for_the_vault_and_then_proceeds` | same `:1736` | `work_queue_list` asks nobody; `work_item_propagate` asks (`VAULT_WORK_QUEUE`), then rebases + retargets as the vault account | same |
| `a_background_pr_read_on_a_locked_vault_is_refused_and_never_asks` | `packages/tddy-session-lifecycle/tests/background_vault_reads_never_prompt_acceptance.rs:146` | the trunk-watch / PR-status read stays refused ("locked") and asks nobody | **green by design** — a guard |

**Contract refinements (pass 2).** The daemon-rpc tests live in the existing
`work_item_git_tools_acceptance.rs` (it owns the GitHub stand-in and the stack world) rather than a new
file. The end-to-end test lives in `tddy-agent-launch` (a `tddy-host-service` test cannot depend on
agent-launch). It drives the peer's start gate directly; forwarding `StartSession` is covered by
`StreamStartSession`'s suites. A schedule firing is not pinned separately: it reads through the same
FailFast identity as the PR-status read.

## TODO

- [x] Record initial discovery (`2026-12-20-vault-prompt-mid-session-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Restructure prerequisite — move `DaemonStackTools` out of `work_queue_tools.rs` (own commit, green baseline recorded)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (orchestrator 2026-12-20, operator AFK; coalescing red added on approval)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Decisions & trade-offs

- **Restructure first** (operator 2026-12-20) rather than a narrower path or a deferral.
- **Resume included** (planner, approved in the PRD): a resume is an operation the operator triggers.
- **Re-resolve rather than re-pin at start**: the github-token handler must recover a session whose
  start met a locked vault, so the Refused-because-locked pin is retried after a settle.

## Technical debt & production readiness

## Refactoring needed

## Validation results
