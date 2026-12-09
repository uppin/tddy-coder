# Changeset — pending passphrase prompts in the inbox and on the Desktop

**Date:** 2026-12-09
**Status:** 🚧 In Progress
**Type:** Feature
**Complexity**: 5 — two proto changes (host.proto, activity.proto), daemon + three web packages + desktop, cross-host delivery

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

- The proto fields and messages above, regenerated in Rust and TypeScript.
- The `PendingPrompt.context` field.
- The `PromptLifecycleSink` trait with a no-op default.
- The new `SessionNotificationSource` variant.
- The web hook and prop signatures, with bodies marked
  `// TODO(prompt-inbox): implement`.
- The failing tests below.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes. Tests issue prompts with a context straight on the registry and
the in-memory backends. No n1 *behaviour* is exercised.
**Concurrent with:** n1, n3
**Blocks:** n4 and n7 (their "the owner sees it waiting" tests need this notification)

    n1 → n2      n1 ⇒ n4, n5, n6, n7      n2 ⇒ n4, n7      n4 ⇒ n7      (n3: standalone)

## Summary and background

See the PRD. The interview (2026-12-09) chose these surfaces:

- the inbox item
- a Desktop OS notification
- prompts from peer daemons

It did **not** choose an app-wide dialog.

## Scope

- [ ] Add `session_id` and `operation` to the proto and the registry.
- [ ] Publish a `PendingPassphrase` notification when a prompt with a session is issued, and a
      resolution notification when it is answered, expires or is cancelled.
- [ ] Add the drawer item and the session banner, which open the dialog bound to that prompt id.
- [ ] Have the dialog show the session label, the operation and the expiry.
- [ ] Add the Desktop notice rule.
- [ ] Deliver across hosts: a peer prompt on the UI-serving daemon's inbox. The answer goes to the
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

| Test | File | Validates |
|---|---|---|
| `a_prompt_issued_for_a_session_carries_its_session_and_operation` | `packages/tddy-host-service/tests/stream_host_prompts_rpc.rs` | proto fields |
| `issuing_a_session_prompt_publishes_a_pending_passphrase_notification_without_the_key_path` | `packages/tddy-daemon/tests/runtime_passphrase_notification_acceptance.rs` | bus, attention, no subject |
| `answering_expiring_or_cancelling_publishes_the_resolution` | same | `resolved` |
| `a_prompt_with_no_session_publishes_nothing` | same | no context → no notification |
| `the_drawer_row_offers_unlock_and_answers_that_prompt_on_its_host` | `packages/tddy-session-web/cypress/component/SessionPendingPassphraseAcceptance.cy.tsx` | item → dialog → `AnswerHostPrompt{daemon_instance_id, prompt_id}` |
| `a_peer_hosts_prompt_appears_in_this_daemons_inbox_and_is_answered_on_the_peer` | same | cross-host |
| `the_session_view_banner_opens_the_same_dialog` | same | session view |
| `another_operators_prompt_reads_as_theirs_and_offers_no_dialog` | same | feed has no such prompt |
| `a_pending_passphrase_is_attention_with_sound_routed_to_the_session` | `packages/tddy-desktop/src-tauri/tests/native_notifications_unit.rs` | desktop rule |
| `a_focused_window_on_that_session_suppresses_it` | same | suppression |

## Decisions & trade-offs

- **Operator decisions (2026-12-09):** the inbox item, the Desktop notification, prompts from peer
  daemons, and no app-wide dialog.
- **Planner's choice:** the key path stays off the notification. The bus is scoped to the OS user,
  while prompts are scoped to the GitHub user.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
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

## Technical debt & production readiness

## Refactoring needed

### From /validate-changes

### From /validate-tests

### From /validate-prod-ready

### From /analyze-clean-code

## Validation results
