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

- [ ] Restructure prerequisite: `DaemonStackTools` out of `work_queue_tools.rs`
- [ ] `github-token` settles + re-resolves a Refused-because-locked identity
- [ ] Work-item git tools and work-queue tools pre-gate
- [ ] Resume gate
- [ ] Background paths stay FailFast (tested)
- [ ] Two-daemon end-to-end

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

## Testing plan

Acceptance over a real `SessionVaults` + registry with answers through the store's registry API; the
github-token path through the real toolcall handler; daemon-rpc tool tests in the style of
`work_item_git_tools_acceptance.rs`; background-never-prompts tests by asserting the registry stays
empty; the end-to-end test with two in-process daemons on the scripted in-memory forward (as
`relay_peer_forwarding_acceptance.rs` builds them).

## Acceptance tests

| Test | File | Validates |
|---|---|---|
| `an_agents_github_token_on_a_locked_vault_raises_one_prompt_naming_the_session` | `packages/tddy-agent-launch/tests/session_github_token_vault_unlock_acceptance.rs` | prompt |
| `the_github_token_is_returned_once_the_vault_is_unlocked` | same | proceeds |
| `a_session_started_on_a_locked_vault_recovers_after_the_unlock` | same | re-resolution |
| `cancel_decline_or_expiry_fails_the_call_naming_the_vault_and_the_daemon` | same | refusals |
| `a_resume_on_a_locked_vault_asks_before_resolving_its_account` | `packages/tddy-agent-launch/tests/resume_vault_unlock_acceptance.rs` | resume |
| `a_work_item_git_tool_waits_for_the_vault_and_then_proceeds` | `packages/tddy-daemon-rpc/tests/work_item_git_vault_gate_acceptance.rs` | git tools |
| `a_work_queue_tool_waits_for_the_vault_and_then_proceeds` | same | stack tools |
| `the_trunk_watch_pr_status_and_a_schedule_never_raise_a_prompt` | `packages/tddy-session-lifecycle/tests/background_vault_reads_never_prompt_acceptance.rs` | background |
| `a_start_forwarded_to_a_peer_with_a_locked_vault_is_unlocked_from_the_local_store` | `packages/tddy-daemon-rpc/tests/peer_vault_unlock_end_to_end_acceptance.rs` | cross-host |

## TODO

- [x] Record initial discovery (`2026-12-20-vault-prompt-mid-session-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Restructure prerequisite — move `DaemonStackTools` out of `work_queue_tools.rs` (own commit, green baseline recorded)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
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
