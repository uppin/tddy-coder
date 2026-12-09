# Changeset — pending passphrase prompts in the inbox and on the Desktop

**Date:** 2026-12-09
**Status:** 🚧 In Progress
**Type:** Feature
**Complexity**: 5 — two proto changes, a kernel field rolled out to 55 literals in 7 crates, the registry, a bus publisher, three web packages and the Desktop, plus cross-host delivery
**PR:** #1188 (draft)

## Initial Discovery

See [2026-12-09-key-unlock-prompt-inbox-initial-discovery.md](./2026-12-09-key-unlock-prompt-inbox-initial-discovery.md).

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-10-21-host-prompt-offered-auth-methods-is-never-sent.md](../todo/2026-10-21-host-prompt-offered-auth-methods-is-never-sent.md) | ⚠ **During.** `HostPromptEvent` gains fields 9 and 10. Do not reuse field 8 (`offered_auth_methods`, pending removal). |
| `packages/tddy-session-web/docs/code-issues/` (1 record) | Check at red that the drawer row files this node touches are not the recorded one. If one is, ask before growing it. |
| `packages/tddy-hosts-web` | No `docs/code-issues/` directory, so not analyzed. |

## Affected packages

- `tddy-service`: `host.proto` (`HostPromptEvent.session_id = 9`, `operation = 10`, enum
  `HostPromptOperation`) and `activity.proto` (`SESSION_NOTIFICATION_SOURCE_PENDING_PASSPHRASE = 7`,
  `PassphraseNotice`)
- `tddy-host-service`:
  - `PendingPrompt.context`, mapped from n1's `PromptContext`
  - a `PromptLifecycleSink` that the registry tells about issue and resolution
- `tddy-daemon-kernel`: `SessionNotificationSource::PendingPassphrase` and `PassphraseNotice`, plus
  bus wiring
- `tddy-daemon`: wires the registry's sink onto the session notification bus
- `tddy-hosts-web`: `useHostPromptAnswer` takes an optional prompt id; the dialog shows the
  session and operation
- `tddy-session-web`: the drawer row attention item, the session-view banner and the
  `sessionNotificationRegistry` entry
- `tddy-desktop` (`src-tauri/src/native_notifications.rs`): the attention and sound rule

## Related documentation

- PRD: [2026-12-09-key-unlock-prompt-inbox-prd.md](./2026-12-09-key-unlock-prompt-inbox-prd.md)
- At wrap: `docs/ft/daemon/session-notifications.md`, `docs/ft/web/hosts-screen-add-key.md`,
  `packages/tddy-desktop/docs/native-notifications.md` and
  `packages/tddy-host-service/docs/host-add-key.md`

## Responsibility

This PR owns **showing** a pending passphrase prompt to the session's owner wherever they are, and
answering it from there.

Owned surface:

- `host.proto`: `HostPromptEvent.session_id` and `HostPromptEvent.operation`, and
  `enum HostPromptOperation` (mirrors n1's `KeyOperation`)
- `activity.proto`: `SESSION_NOTIFICATION_SOURCE_PENDING_PASSPHRASE`, and
  `message PassphraseNotice { daemon_instance_id, prompt_id, operation, expires_at_unix_ms, resolved }`
  on the session notification
- `tddy-host-service`: `PendingPrompt.context: Option<PromptContext>`, and
  `trait PromptLifecycleSink { fn issued(&self, prompt: &PendingPrompt); fn resolved(&self, prompt_id: &str, how: PromptResolution); }`
- `tddy-daemon-kernel`: `SessionNotificationSource::PendingPassphrase` and the
  `SessionNotification.passphrase: Option<PassphraseNotice>` field
- `tddy-hosts-web`: `useHostPromptAnswer(instanceId, active, sessionToken, promptId?)`, and the
  `HostPassphraseDialog` props `sessionLabel` and `operation`
- `tddy-session-web`: `PendingPassphraseItem` (drawer row and session-view banner)
- `tddy-desktop`: `desktop_notice_for` handles `PendingPassphrase`

## Boundaries

- **Raises no new prompt.** The prompts it shows are the start clone's and the target's (n1) and,
  later, those of n4–n7.
- **Does not change who may stream or answer.** That is n3.
- **No app-wide modal.** No Telegram answer path.
- **The notification never carries the key path or any secret.**

## Placement

**Streak:** `#key-unlock` — n2 of 7
**Unit:** stack `agent-key-loader`, position 2 of 6 (n1 · **n2** · n4 · n5 · n6 · n7)
**Base:** `feature/key-unlock/agent-key-loader` (n1)
**Why stacked:** it compiles against n1's `PromptContext` and `KeyOperation`, and n4 and n7 need its
notification.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**. Implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` agent-key-loader | `PromptContext`, `KeyOperation`, `PassphraseRequest` in `tddy-ssh-key`; `AskpassEndpoint` issuing with `request.wait.ttl()` | maps `request.context` into `PendingPrompt.context` and the proto fields | change the asker trait, the wait, or the loader |

## Draft PR contract

The contract commit publishes the following. Each stub is marked `// TODO(prompt-inbox): implement`.

**Protos** (generated Rust and TypeScript included):
- `HostPromptEvent.session_id = 9` and `operation = 10`, with `enum HostPromptOperation`.
- `SESSION_NOTIFICATION_SOURCE_PENDING_PASSPHRASE = 7`.
- `SessionNotificationEvent.passphrase = 14`, a `PassphraseNotice`.
- `activity.proto` gets its own `enum PassphraseOperation`. It mirrors `HostPromptOperation`
  value for value, because importing `host.proto` from `activity.proto` breaks the generated host
  service module.

**`tddy-daemon-kernel`:**
- `SessionNotificationSource::PendingPassphrase`.
- `PassphraseNotice { daemon_instance_id, prompt_id, operation: KeyOperation, expires_at_unix_ms, resolved }`.
- `SessionNotification.passphrase: Option<PassphraseNotice>`. Following the precedent of `ended`,
  `passphrase: None` is added to every full-field literal: 55 literals in 7 crates.
- A re-export of `tddy_ssh_key::KeyOperation`.

**`tddy-host-service`:**
- `PendingPrompt.context: Option<PromptContext>`.
- `enum PromptResolution { Answered, Expired, Cancelled }`.
- `trait PromptLifecycleSink { issued, resolved }`, with no-op defaults.
- `InMemoryHostPromptRegistry::with_lifecycle_sink`, stubbed.
- `HostPromptEvent` is built with an empty `session_id` and an `Unspecified` operation until green.

**`tddy-session-lifecycle`:** `passphrase_notices::PassphraseNoticePublisher::new(bus, os_user_for_github, sessions_base_for, agents, daemon_instance_id)`,
implementing `PromptLifecycleSink`, stubbed. It sits here because this crate depends on both the
host service and the bus. The daemon's part is one wiring line, added at green.

**Match arms on the new source:**
- The wire mapping and the storage DTO map it to its own variant.
- Telegram declines it (boundary: no Telegram answer path).
- Session watches match nothing for it yet. n7 decides which watch an orchestrator's start wakes.

**Web:**
- `useHostPromptAnswer(instanceId, active, sessionToken, promptId?)`.
- `HostPassphraseDialog` props `sessionLabel?` and `operation?`.
- `PendingPassphraseItem({ sessionId, sessionLabel, variant: "row" | "banner" })`, mounted in
  `SessionDrawerItem` and `SessionMainPane`.
- `sessionNotificationRegistry.recordPassphraseNotice` / `pendingPassphrase`, wired from
  `useSessionNotifications`.

**The failing tests** listed below.

## Green wave

**Wave:** 2 of 3. Pass 2 moved it from wave 1, because the code disproved the plan. The context
reaches the registry through n1's `HostPromptRegistry::issue_with` (#1187). n1 publishes that
method so that the two nodes don't both rewrite `issue`. This node's Rust tests therefore need
n1's `issue_with` behaviour.
**Greenable independently:** no. It needs n1's `issue_with`, after which green adds the one
context line.
**Concurrent with:** n4, n5, n6, once n1 is green. n3 is standalone.
**Blocks:** n4 and n7 (their "the owner sees it waiting" tests need this notification).

    n1 → n2      n1 ⇒ n2 (issue_with), n4, n5, n6, n7      n2 ⇒ n4, n7      n4 ⇒ n7      (n3: standalone)

## Summary and background

See the PRD. The interview (2026-12-09) chose these surfaces:

- the inbox item
- a Desktop OS notification
- prompts from peer daemons

It did **not** choose an app-wide dialog.

## Scope

- [x] Add `session_id` and `operation` to the proto and the registry.
- [x] Publish a `PendingPassphrase` notification when a prompt with a session is issued, and a
      resolution notification when it is answered, expires or is cancelled.
- [x] Add the drawer item and the session banner, which open the dialog bound to that prompt id.
- [x] Have the dialog show the session label, the operation and the expiry.
- [x] Add the Desktop notice rule.
- [x] Deliver across hosts: a peer prompt on the UI-serving daemon's inbox. The answer goes to the
      raising host (`daemon_instance_id`).

## Technical changes

### State A

- `useHostPromptAnswer` is mounted only by `CreateSessionPane` and `SessionsDrawerScreen` (while
  resuming).
- `HostPromptEvent` has no session.
- `StreamSessionNotifications` is daemon-level and filtered by OS user.
- `desktop_notice_for` sounds for `PendingQuestion`.

### State B

As the PRD describes.

## Testing plan

The levels are:

- Rust integration: `tddy-host-service`, plus `tddy-daemon` runtime wiring.
- Cypress component, using `mountWithRpc` and `anInMemoryRpcBackend`.
- Desktop unit.

## Acceptance tests

**Status (pass 2):** written and failing red. The operator approved them on 2026-12-09.

| Test | File | Validates |
|---|---|---|
| `a_prompt_issued_for_a_session_carries_its_session_and_operation` | `packages/tddy-host-service/tests/stream_host_prompts_rpc.rs` | proto fields 9 and 10 |
| `issuing_a_session_prompt_publishes_a_pending_passphrase_notification_without_the_key_path` | `packages/tddy-session-lifecycle/tests/passphrase_notices_acceptance.rs` | bus, OS user, label, attention, notice, no key path |
| `answering_the_prompt_publishes_its_resolution_as_activity` | same | `resolved`, activity |
| `a_prompt_nobody_answers_publishes_its_resolution_when_it_expires` | same | expiry is a resolution |
| `a_prompt_with_no_session_publishes_nothing` | same | no context, no notification (asserted with a session prompt as the sentinel, no sleep) |
| `the drawer row offers unlock and answers that prompt on its host` | `packages/tddy-session-web/cypress/component/SessionPendingPassphraseAcceptance.cy.tsx` | item, dialog bound to that prompt even after a later one, then `AnswerHostPrompt{daemon_instance_id, prompt_id}` |
| `a peer host's prompt appears in this daemon's inbox and is answered on the peer` | same | cross-host, using a per-daemon backend |
| `the session view banner opens the same dialog` | same | session view |
| `another operator's prompt reads as theirs and offers no dialog` | same | the feed lacks the prompt |
| `a_pending_passphrase_is_attention_with_sound_routed_to_the_session` | `packages/tddy-desktop/src-tauri/tests/native_notifications_unit.rs` | Desktop sound and route |
| `a_focused_window_on_a_session_waiting_for_a_passphrase_suppresses_its_notice` | same | suppression. The existing focus rule already covers it, so it passes and pins it. |

**Moved:** pass 1 planned the bus tests in `tddy-daemon/tests/runtime_passphrase_notification_acceptance.rs`.
They now test the publisher where it lives.

## Decisions & trade-offs

- **Operator decisions (2026-12-09):** the inbox item, the Desktop notification, prompts from peer
  daemons, and no app-wide dialog.
- **Planner's choices:**
  - The key path stays off the notification. The bus is scoped to the OS user, while prompts are
    scoped to the GitHub user.
  - Pass 2 forced the local `PassphraseOperation` enum, the publisher's placement and the wave
    change (see the sections above).

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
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

## Technical debt & production readiness

## Refactoring needed

### From @red (TDD Red Phase)

- `packages/tddy-session-web/cypress/support/rpc/hostPromptFeed.ts` is a third copy of the host
  prompt feed fake (after `tddy-hosts-web`'s and `tddy-web`'s, which are identical), grown by
  `session_id` and `operation`. `cypress/support/hostKeys.ts` is a subset of `tddy-hosts-web`'s.
  Cypress support is not exported across packages; a shared testkit export would retire all three.
- `useHostPromptsFor` holds only the latest prompt of a host. The drawer-row test raises a second
  prompt after the session's own, so a `promptId`-bound answer hook must keep its own prompt when a
  later one lands (filter frames by id on arrival, or track prompts by id), not filter the latest.

### From /validate-changes

### From /validate-tests

### From /validate-prod-ready

### From /analyze-clean-code

## Validation results

### /validate-changes (2026-12-09, run after green)

**Stack gate:** rebased on `master` (the PR was repointed after #1187 merged); `origin/master..HEAD`
holds this PR's four commits only — planning docs, draft contract, web green, Rust green. No leak.

**Boundary checks (6a):**

| Check | Result |
|---|---|
| Scope items implemented or deferred | ✅ all six Scope items implemented |
| `## Responsibility` delivered | ✅ no `TODO(prompt-inbox)` stubs left (grep clean) |
| `## Dependencies` not implemented here | ✅ n1's `issue_with`, `PromptContext`, `KeyOperation` consumed, not re-implemented |
| `## Boundaries` respected | ✅ raises no prompt; streaming/answering untouched (n3); no app-wide modal; the notification never carries the key path; Telegram declines the source; session watches match nothing for it (n7 decides) |
| No dependent's behaviour | ✅ nothing asserts n4–n7 surface |
| Diff contains only this PR's files | ✅ 86 files, all claimed by the changeset (proto + generated, the 55-literal rollout, the owned surfaces, the approved tests, Cargo.lock) |
| Parent-owned files intact | ✅ no deletions |

**Build validation (scoped, local):** `cargo test` green for the three acceptance targets
(host-service stream 4/4, session-lifecycle passphrase notices 4/4, desktop native notifications
27/27); `cargo check --tests` green for tddy-daemon-rpc, tddy-host-roster, tddy-telegram-control,
tddy-session-activity, tddy-daemon-kernel, tddy-service; `cargo check` green for tddy-daemon;
`clippy -D warnings` and `fmt` clean for the touched Rust packages. Web: the target Cypress spec
4/4, the shared-dialog regression specs green (hosts add-key 15/15 and 14/14, create-session 7/7
and 3/3), `bun test src` green for both web packages, typecheck clean in `src/`. Everything
workspace-wide is CI's.

**Changeset sync:** all Scope items ✅; no items added beyond the plan.

**Notes:**
- The green phase added the publisher's expiry *timing* (a task sleeping to `expires_at`), because
  the registry only reaps its map when next touched — an expiry with no further registry activity
  must still publish its resolution. This is within this node's surface (the publisher owns the
  timing; the registry still reports a reap it observes as `Expired`).
- `PendingPassphraseItem` keeps the dialog open on `onCancel` without disowning the outstanding
  prompt, and surfaces a host refusal instead of flickering to "another operator's key"; both are
  within the PRD's dialog behaviour, no test asserts against them.

