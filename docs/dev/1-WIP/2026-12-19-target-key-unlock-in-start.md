# Changeset: tddy unlocks a target's locked SSH key inside the start

**Date**: 2026-12-19
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 3 — seven packages and one proto field/enum value, but each change is local to one seam (the start's asker, the registry, the loader); no new process or transport
**Snapshot mode:** full — Rust packages and `session.proto` change
**Work item:** n125 (orchestrator queue `01a20f10…`), from investigation n124

## Initial Discovery

[`2026-12-19-target-key-unlock-in-start-initial-discovery.md`](./2026-12-19-target-key-unlock-in-start-initial-discovery.md)

## Prerequisites

- ⚠ DURING — `packages/tddy-agent-launch/docs/code-issues/complexity-cli-branch-starts-start-cli-harness-from-request.md`
  (unclaimed). This change edits the sibling `start_cli_harness` in the same file, not that
  function. Constraint: `start_cli_harness` (already ~105 lines) must **not** grow — the two key
  settles move into one helper method, so it shrinks.
- ⚠ DURING — `packages/tddy-agent-launch/docs/code-issues/complexity-svc-start-session-core-start-session-core.md`
  (unclaimed). Only the dispatch line to `start_cli_harness` changes (one argument added); no growth.
- — `packages/tddy-host-service/src/host_prompts.rs` is 539 lines with ~126 of them its inline tests
  (production ≈ 413): under budget; `withdraw` adds ~20.
- ℹ ANSWERED — [2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md](../todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md):
  unrelated to the start path; its remedy wording (`ssh-add`) changes with the refusal texts here.
- — [2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md](../todo/2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md):
  same deadline, different concern (a long clone). This change keeps the deadline as is and bounds
  the prompt inside it.
- No 🚧 claimed issue in the path. `tddy-ssh-key`, `tddy-service`, `tddy-session-files`,
  `tddy-tool-engine` and `tddy-session-create-web` have no `docs/code-issues/` — not analyzed.

## Affected Packages

- [tddy-ssh-key](../../../packages/tddy-ssh-key/) — `PromptWait::Within`, target agent start, refusal texts
- [tddy-host-service](../../../packages/tddy-host-service/) — `HostPromptRegistry::withdraw`, askpass withdraw-on-drop
- [tddy-agent-launch](../../../packages/tddy-agent-launch/) — start-aware asker, cancel/expiry threading, deadline detail
- [tddy-service](../../../packages/tddy-service/) — `StartPhase.Step.STEP_KEY_UNLOCK`, `StartPhase.detail`
- [tddy-session-files](../../../packages/tddy-session-files/) — `AttachmentProgressSink::begin_phase_about`
- [tddy-tool-engine](../../../packages/tddy-tool-engine/) — ledger step detail
- [tddy-session-create-web](../../../packages/tddy-session-create-web/) — key-unlock row

## Related Feature Documentation

- [PRD-2026-12-19-target-key-unlock-in-start.md](../../ft/daemon/1-WIP/PRD-2026-12-19-target-key-unlock-in-start.md)

## Summary

An orchestrated start on a target with a locked git key parked silently on a 600 s passphrase prompt
inside a 600 s deadline and failed "no step was running". This makes the wait a visible start step,
ties the prompt to the orchestrating session's inbox, bounds it inside the deadline so it fails
naming the key, honours the start's cancel (withdrawing the prompt), starts a target ssh-agent when
there is none, and removes every manual-`ssh-add` remedy from the refusal texts.

## Background

Operator requirement (2026-12-19): tddy loads a locked key into the target's agent itself; a person
is only ever asked for the passphrase, through tddy's own prompt; no error text suggests a manual
`ssh-add`. Root cause: investigation n124 (see discovery).

## Scope

- [x] (a) The passphrase wait is a `key_unlock` start step with a detail; logged when raised; the
      prompt of an agent tool's start belongs to the orchestrating session
- [x] (b) The prompt's wait ends `KEY_PROMPT_MARGIN` (30 s) before the start's deadline
- [x] (c) The start's cancel ends the wait at once; an abandoned prompt is withdrawn
- [x] (d) tddy starts a target agent when none answers; no refusal text suggests `ssh-add`
- [x] Web: the New-session form lists the key-unlock step and its detail
- [ ] Feature docs updated at wrap (target-session-ssh-key, clone-ssh-passphrase, session-agent-roster)

## Technical Changes

### State A (Current)

- `start_cli_harness` settles the connection key (plain-ssh targets) and the git key with
  `KeyPrompting::AskOperator { wait, context: PromptContext { session_id: None, .. } }`;
  `wait = MidSession` (600 s) when `orchestrator_session_id` is set, else `AtStart` (120 s).
- No progress is reported during the settle; the start's `CancellationToken` does not reach it.
- `AskpassEndpoint::ask` issues the prompt with `ttl = wait.ttl()` and waits for it; a dropped ask
  leaves the prompt pending until it expires. `HostPromptRegistry` has no withdraw.
- `PassphraseNoticePublisher` ignores session-less prompts.
- `check_the_key` refuses `PassphraseWithoutAgent` when no agent answers on the target; nothing is
  asked or started.
- Every `KeyRefusal` Display text's remedy is `ssh-add <key> on the machine`.
- `StartPhase { step, boundary }`, steps 1-6; the deadline names a running step by name only.

### State B (Target)

- **`tddy-agent-launch::start_key_unlock`** (new, `pub` module): `StartKeyAsker<'a>` implements
  `OperatorPassphrase` over an inner asker, the start's `AttachmentProgressSink`, its
  `CancellationToken` and its `expires_at: tokio::time::Instant`. Its `ask`:
  1. logs `info` — `start waits for the passphrase of {subject}, asked of {operator}`;
  2. begins `STEP_KEY_UNLOCK` with detail `waiting for the passphrase of {subject}`;
  3. bounds the wait: `PromptWait::Within(min(request.wait.ttl(), expires_at − now − KEY_PROMPT_MARGIN))`;
     no time left → `AskpassOutcome::Expired` without asking;
  4. races the inner ask against `cancel.cancelled()` → `Refused("the session start was cancelled")`;
  5. ends the step on an answer (a failed step reports no end, per the sink's contract).
  `pub const KEY_PROMPT_MARGIN: Duration = 30 s`.
- `start_prompting` ties the prompt to `orchestrator_session_id` when set
  (`PromptContext.session_id = Some(..)`); a form start keeps `None`.
- `start_here` computes `expires_at` beside the `StartDeadline` and passes a `StartBounds { cancel,
  expires_at }` through `start_here_body` to `start_cli_harness`, which wraps its asker in
  `StartKeyAsker` for **both** settles, moved into one helper (`settle_the_target_keys`) so
  `start_cli_harness` shrinks.
- `StartDeadline`'s relay keeps the running step's detail; `deadline_exceeded` says
  `it was on its key_unlock step: waiting for the passphrase of …`.
- **`tddy-ssh-key`**: `PromptWait::Within(Duration)` (`ttl()` = the bound). In
  `settle_key_for_ssh_host`, a `PassphraseWithoutAgent` on `KeySite::Target` **with** `AskOperator`
  starts an agent: `ssh-agent -a "$HOME/.ssh/agent.sock"` (a stale socket nobody answers on is
  removed first), its pid written to `~/.ssh/tddy-agent.pid`; then the key is checked again (now
  `NotLoaded`, pinned at the stable link) and asked for as before. `FailFast` starts nothing.
  Refusal texts: no `ssh-add` anywhere — remedies are *start again and answer tddy's passphrase
  prompt*, *give the key no passphrase* (where it applies), *Forward my SSH agent*; `LoadFailed`
  reads `tddy could not load {key} into the agent at {agent} on {shell}: {why}`.
- **`tddy-host-service`**: `HostPromptRegistry::withdraw(&self, prompt_id: &str)` — default no-op;
  `InMemoryHostPromptRegistry` removes an outstanding prompt and tells the sink
  `PromptResolution::Cancelled` (nothing for an unknown or already-resolved one). The
  `OperatorPassphrase` impl holds a guard that withdraws its prompt when the ask is dropped
  unresolved.
- **`session.proto`**: `STEP_KEY_UNLOCK = 7` ("Waiting for the operator to unlock an SSH key the
  start needs; its detail names the key"); `StartPhase.detail` (`string detail = 3`, never a secret).
- **`tddy-session-files`**: `AttachmentProgressSink::begin_phase_about(step, detail)`.
- **`tddy-tool-engine`**: ledger `StartStep.detail: Option<String>` (serde default, skipped when
  `None`); `step_of` maps `KeyUnlock → "key_unlock"` and keeps the detail.
- **`tddy-session-create-web`**: `StartProgressStep.detail?`; `STEP_ROWS[KEY_UNLOCK] = { name:
  "key-unlock", label: "Unlocking SSH key" }`; the active row shows the detail.

### Delta (What's Changing)

#### tddy-ssh-key
`prompt.rs` (Within), `settle.rs` (start the agent before asking), `target_git_key.rs` (the start
command + stale-socket check), `key.rs` (texts). Tests: `tests/settle_key.rs`. `PromptWait::Within` is published whole in the contract commit
(its `ttl()` is the bound itself), so it has no separate red test.

#### tddy-host-service
`host_prompts.rs` (withdraw), `askpass/operator_passphrase.rs` (guard). Tests: `host_prompts.rs`
inline, `tests/askpass_prompt_rpc.rs`.

#### tddy-agent-launch
New `src/start_key_unlock.rs`; `target_start_agent.rs` (session id), `cli_branch_starts.rs`
(helper, wrapper), `svc_start_session_core.rs` (bounds), `start_deadline.rs` (detail), `lib.rs`.
Tests: `tests/start_key_unlock_acceptance.rs` (new), `tests/session_start_deadline.rs`,
`tests/target_key_passphrase_acceptance.rs`, `tests/target_login_support/mod.rs` (kill the agent
tddy started, by its pid file), `src/target_start_agent/tests.rs`.

#### tddy-service / tddy-session-files / tddy-tool-engine / tddy-session-create-web
As in State B. Tests: `tddy-tool-engine/tests/start_ledger.rs`;
`tddy-session-create-web/cypress/component/CreateSessionStartProgress.cy.tsx`.

#### Existing assertions updated in the contract commit (old `ssh-add` remedy text — red until step 3)
`tddy-agent-launch/tests/{target_connection_key,target_key_passphrase,target_git_key,target_agent_git_ssh}_acceptance.rs`,
`tddy-session-lifecycle/tests/target_git_key_session_acceptance.rs`,
`tddy-daemon-rpc/tests/settling_git_key_gate_acceptance.rs`.

## Implementation Milestones (green steps)

1. Proto + sink + ledger: `STEP_KEY_UNLOCK`, `detail`, `begin_phase_about`, ledger detail (tests 14).
2. Deadline detail (test 4).
3. `tddy-ssh-key`: refusal texts (test 10; the updated assertions in the suites listed above go green with it).
4. Target agent start (tests 6, 7).
5. Registry withdraw + askpass guard (tests 12, 13).
6. `StartKeyAsker` + session id + threading in `start_cli_harness` (tests 1, 2, 3, 5, 8, 9).
7. Web row (test 15).
8. Scoped gates: `./test -p` per touched package, `./dev cargo clippy -p <pkg> --all-targets -- -D warnings`.

## Testing Plan

### Testing Strategy

The decisive behaviour — a start that waits on a passphrase — is tested at the **start's own seam**:
the real `StartDeadline` running `tddy_ssh_key::settle_git_key` with a `StartKeyAsker`, against an
`InMemoryShell` scripted as a target whose key is locked, on a **paused clock** (no real process,
so auto-advance cannot race a subprocess). The two paths that need a real `ssh-agent` (an answered
load; a target with no agent) run on the existing throwaway target login, without a paused clock.
The registry and askpass guard are tested against the real `InMemoryHostPromptRegistry` and
`AskpassEndpoint`.

### Acceptance Tests

| # | Test | File | Asserts |
|---|---|---|---|
| 1 | `an_agent_tools_start_whose_passphrase_nobody_answers_fails_naming_the_key_before_its_deadline` | `packages/tddy-agent-launch/tests/start_key_unlock_acceptance.rs` | 600 s deadline, owner never answers (expires at its wait): `FAILED_PRECONDITION` naming `id_ed25519` and `remote-big`, finished before 600 s |
| 2 | `a_start_waiting_on_a_passphrase_reports_the_key_unlock_step_naming_the_key` | same | progress carries `STEP_KEY_UNLOCK` begin with detail `waiting for the passphrase of … on coder target remote-big` |
| 3 | `a_cancelled_start_stops_waiting_for_the_passphrase_at_once` | same | start's cancel fired mid-prompt → the settle ends with a refusal naming the cancel, no time spent |
| 4 | `a_deadline_that_expires_while_a_step_waits_names_what_it_waits_on` | `packages/tddy-agent-launch/tests/session_start_deadline.rs` | stuck in `key_unlock` with a detail → `DEADLINE_EXCEEDED` message names `key_unlock` and the detail |
| 5 | `an_answered_passphrase_is_loaded_into_the_targets_agent_and_the_key_unlock_step_ends` | `packages/tddy-agent-launch/tests/target_key_passphrase_acceptance.rs` | real login: `Ok(InAgent)`, the agent holds the key, step began and ended |
| 6 | `a_target_without_an_agent_gets_one_started_and_the_answered_key_loaded_into_it` | same | real login, no agent: `Ok(InAgent)` at `~/.ssh/agent.sock`, agent holds the key, stable link points there |
| 7 | `failing_fast_on_a_target_without_an_agent_starts_no_agent` | same | `PassphraseWithoutAgent`, no `~/.ssh/agent.sock` |
| 8 | `an_agent_tools_start_ties_its_prompt_to_the_orchestrating_session` | `packages/tddy-agent-launch/src/target_start_agent/tests.rs` | `context.session_id == Some("home-1")` |
| 9 | `a_form_start_ties_its_prompt_to_no_session` | same | `context.session_id == None` |
| 10 | `no_key_refusal_suggests_ssh_add_and_each_names_its_key` | `packages/tddy-ssh-key/tests/settle_key.rs` | every key-bearing variant's status text contains the key and not `ssh-add` (replaces `a_key_refusal_is_a_failed_precondition_naming_the_key_and_ssh_add`) |
| 12 | `a_withdrawn_prompt_is_no_longer_pending_and_resolves_cancelled` | `packages/tddy-host-service/src/host_prompts.rs` (tests) | withdraw → not pending, sink saw `Cancelled`, a later answer is `UnknownPrompt` |
| 13 | `a_loader_ask_nobody_waits_on_any_more_withdraws_its_prompt` | `packages/tddy-host-service/tests/askpass_prompt_rpc.rs` | the loader's ask task aborted → its prompt is no longer pending |
| 14 | `a_step_that_says_what_it_waits_on_keeps_it_in_the_ledger` | `packages/tddy-tool-engine/tests/start_ledger.rs` | ledger step `key_unlock`, `running`, detail kept |
| 15 | `lists the key-unlock step with the key it waits on` | `packages/tddy-session-create-web/cypress/component/CreateSessionStartProgress.cy.tsx` | row `create-session-start-step-key-unlock` active, shows the detail |

### Red status (contract commit)

Every test above fails for its intended reason on the contract commit, except two that pin current
behaviour the change must keep: `failing_fast_on_a_target_without_an_agent_starts_no_agent` (7)
and `a_form_start_ties_its_prompt_to_no_session` (9). The updated old-text assertions are red:
`an_unanswered_loader_prompt_fails_naming_the_key_and_the_fix`,
`failing_fast_refuses_a_locked_key_as_not_loaded_without_asking` (and the four other suites'
refusal assertions, not run locally — CI).

The contract commit publishes stubs marked `FIXME(n125)`: `AttachmentProgressSink::begin_phase_about`
(drops the detail), the ledger fold (drops the detail), `StartKeyAsker::ask` (forwards unchanged),
`HostPromptRegistry::withdraw` (default no-op, not overridden).

## Technical Debt & Production Readiness

- Resume paths (`svc_resume_session.rs`, `opencode_cli_spawn/resume.rs`) keep their prompting; they
  are not under `StartDeadline` and know their session id — out of scope.
- An orchestrating session on another daemon: the inbox notice is published on the daemon that
  raised the prompt; its label lookup falls back when the session is not local.

## Decisions & Trade-offs

- **Operator (2026-12-19, AskUserQuestion):** tddy starts an agent on a target that has none; the
  web form shows the step; abandoned prompts are withdrawn. All three were the recommended options.
- The step is reported by a wrapper asker in `tddy-agent-launch`, not inside `tddy-ssh-key`: only
  an actually-raised prompt is a wait worth a step, and the loader stays free of start concepts.
- The prompt is bounded by `PromptWait::Within` rather than a timeout around the ask, so the
  dashboard prompt and the inbox item expire when the start stops waiting.
- **Green deviations (accepted at review):** the two settles are two helpers
  (`settle_the_start_connection_key`, `settle_the_start_git_key` in `target_start_agent.rs`), not
  one — the connection key must be settled before `agent_to_launch` (its probe is the first dial)
  and the git key after it; `start_cli_harness` shrank by ~50 lines. `StartBounds { cancel,
  expires_at }` replaces `start_here_body`'s `cancel` parameter (clippy `too_many_arguments`). A
  target agent that cannot be started is refused `KeyRefusal::Unreachable` naming why — never a
  silent fallback. The askpass withdraw guard disarms once the wait returns (answered or expired),
  so only an ask dropped mid-wait withdraws.
- Margin 30 s: enough for the refusal to travel back before `StartDeadline` fires, small against
  the 600 s default.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

### /validate-changes (2026-12-19, d82fc5a00 on origin/master 0948f5fb0)

- Ordinary branch, base `master`, on its latest tip; 38 files, 13 packages. Snapshot mode: full (off).
- Risk summary: Critical 0 · Warning 1 · Info 2.
- ⚠ WARNING — a withdrawn prompt leaves the registry and the inbox, but a dashboard dialog already
  showing it stays until the prompt's own expiry (`StreamHostPrompts` carries no resolution).
  Bounded by the start deadline less 30 s. Recorded:
  [2026-12-19-host-prompt-stream-does-not-retract-a-withdrawn-prompt.md](../todo/2026-12-19-host-prompt-stream-does-not-retract-a-withdrawn-prompt.md);
  PRD wording corrected.
- ℹ INFO — a target agent that cannot be started is refused `UNAVAILABLE`
  (`KeyRefusal::Unreachable`, "no ssh-agent runs there and one could not be started: …"), which
  does not name the key; the transport-level framing is deliberate (nothing about the key failed).
- ℹ INFO — clippy `-D warnings` for `tddy-agent-launch`, `tddy-tool-engine`, `tddy-session-files`
  stops on the known macOS-only unused import in `tddy-session-activity/src/session_deletion.rs:10`
  (not this change; CI does not flag it); without `-D` the only warning is that one.
- Build: `tddy-ssh-key`, `tddy-host-service`, `tddy-agent-launch`, `tddy-tool-engine`,
  `tddy-session-files` built and tested locally. `tddy-session-split`, `tddy-daemon-kernel`,
  `tddy-session-lifecycle`, `tddy-daemon-rpc` change only test files (a `..Default::default()` on a
  `StartPhase` literal; refusal-text assertions) — left to CI.
- Changeset sync: every Scope item ✅; no 🆕 additions beyond the recorded green deviations; no
  `FIXME(n125)` left (`grep -rn "FIXME(n125)" packages` empty).

## TODO

- [x] Record initial discovery (`2026-12-19-target-key-unlock-in-start-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved by the operator 2026-12-19)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
