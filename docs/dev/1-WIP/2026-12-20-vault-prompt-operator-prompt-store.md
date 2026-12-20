# Changeset: The serving daemon keeps your prompts, and you answer them there

**Date**: 2026-12-20
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — a new proto service, a change of the prompt registry's answer handoff that three consumers in two crates absorb, daemon wiring on HTTP + IPC, and three web packages; ordering semantics (prime-then-follow, resolution after answer)
**Snapshot mode:** full

## Initial Discovery

See [`2026-12-20-vault-prompt-operator-prompt-store-initial-discovery.md`](./2026-12-20-vault-prompt-operator-prompt-store-initial-discovery.md).

## Prerequisites

- [2026-12-19-host-prompt-stream-does-not-retract-a-withdrawn-prompt.md](../todo/2026-12-19-host-prompt-stream-does-not-retract-a-withdrawn-prompt.md) — ✅ **RESOLVED HERE**: the store's feed carries every resolution, and the dialogs close on it. (n4 adds resolutions to the peer `StreamHostPrompts` feed; this node resolves the operator-visible problem.)
- `tddy-host-service/src/host_prompts.rs` is 616 lines (no record yet) — the reply type and the resolution feed go in a **new module** `host_prompts/reply.rs`; `host_prompts.rs` changes only signatures.
- [2026-10-17-oversized-files-this-change-grew-by-wiring.md](../todo/2026-10-17-oversized-files-this-change-grew-by-wiring.md) — **during**: the daemon's service mount grows by one line per transport; `CreateSessionPane.tsx` is not touched (the prompt component is `HostStartPassphrasePrompt.tsx`).
- `packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md`, `oversized-file-session-main-pane.md` — **during**: not touched; `PendingPassphraseItem.tsx` (237) carries the change.
- [2026-09-24-keyring-store-deferred-oversized-file-splits.md](../todo/2026-09-24-keyring-store-deferred-oversized-file-splits.md) — **during**: the answer request joins `tddy-service/build.rs`'s redacted-Debug list (one entry).

## Related documentation

- PRD: [`docs/ft/web/1-WIP/PRD-2026-12-20-vault-prompt-operator-prompt-store.md`](../../ft/web/1-WIP/PRD-2026-12-20-vault-prompt-operator-prompt-store.md)
- Feature: [hosts-screen-add-key.md](../../ft/web/hosts-screen-add-key.md), [clone-ssh-passphrase.md](../../ft/daemon/clone-ssh-passphrase.md), [session-notifications.md](../../ft/daemon/session-notifications.md)

## Responsibility

- `tddy-service`: new `proto/operator_prompts.proto` — `service OperatorPromptService`:
  - `StreamOperatorPrompts(StreamOperatorPromptsRequest{session_token}) returns (stream OperatorPromptUpdate)`;
    `OperatorPromptUpdate { oneof { OperatorPrompt issued; OperatorPromptResolved resolved; } }`;
    `OperatorPrompt { prompt_id, daemon_instance_id, host.HostPromptKind kind, subject, expires_at_unix_ms, session_id, host.HostPromptOperation operation }`;
    `OperatorPromptResolved { prompt_id, daemon_instance_id, OperatorPromptResolution resolution }` (ANSWERED, EXPIRED, CANCELLED, DECLINED).
  - `AnswerOperatorPrompt(AnswerOperatorPromptRequest{session_token, daemon_instance_id, prompt_id, bytes answer}) returns (AnswerOperatorPromptResponse{accepted, rejection_reason})` — redacted Debug.
  - `DeclineOperatorPrompt(DeclineOperatorPromptRequest{session_token, daemon_instance_id, prompt_id}) returns (DeclineOperatorPromptResponse{accepted})`.
- `tddy-host-service`:
  - `host_prompts/reply.rs`: `pub enum PromptReply { Encrypted(Vec<u8>), Plaintext(tddy_ssh_key::Passphrase), Declined }`; `AnswerHandoff` carries `PromptReply`.
  - `HostPromptRegistry`: `answer_plaintext(prompt_id, answered_by, Passphrase, now)`, `decline(prompt_id, declined_by, now)`, and a feed of `PromptEvent { Issued(PendingPrompt), Resolved(prompt_id, PromptResolution) }` (`PromptResolution` gains `Declined`). `answer` (ciphertext) keeps its meaning for `AnswerHostPrompt`.
  - New `operator_prompt_store.rs`: the `OperatorPromptService` impl over the local registry — `operator_only` on all three; `tddy_rpc::require_this_machine` on answer and decline; daemon id filter (this daemon only in this node; another id is refused "not this daemon's prompt").
  - Consumers absorb `PromptReply`: `askpass/endpoint.rs` (`Plaintext` → no decrypt, `Declined` → `Refused("declined")`), `host_messages.rs` AddHostKey.
- `tddy-screen-sharing`: `host_desktop_sign_in.rs` absorbs `PromptReply` (`Plaintext` carries the encoded `DesktopCredentialAnswer`).
- `tddy-daemon`: mount `OperatorPromptService` on the HTTP router and the Desktop IPC roster.
- `tddy-hosts-web`: `useOperatorPrompts()` (feed over the serving daemon's same-origin/IPC client), `useOperatorPromptAnswer()` (answer + decline), `isThisMachineOrigin` reuse from n1; `HostAddKeyAction` / `HostPassphraseDialog` answer this daemon's prompts through them.
- `tddy-web`: `HostStartPassphrasePrompt.tsx` uses them for this daemon's prompts.
- `tddy-session-web`: `PendingPassphraseItem.tsx` uses them for this daemon's prompts; closes on resolution.

## Boundaries

- Does not follow peers' prompt feeds, encrypt for peers, pin keys daemon-side, or remove browser
  crypto (n4). Prompts of **other** daemons keep today's per-host LiveKit path in this node.
- Does not add any prompt kind (n3 adds `VAULT_PASSPHRASE`).
- Does not change `StreamHostPrompts` / `AnswerHostPrompt` on the wire.
- Does not move the desktop sign-in dialog onto the store (n4); only its consumer absorbs the reply type.

## Placement

**Streak:** `#vault-prompt` — n2 of 5
**Unit:** stack `loopback-secret-transport` — position 2 of 5 (n1 · **n2** · n3 · n4 · n5)
**Base:** `feature/vault-prompt/loopback-secret-transport` (n1)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** the answer and decline RPCs are gated by n1's `require_this_machine`, and its tests exercise n1's locality rule.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` loopback-secret-transport | `tddy_rpc::{caller_locality, require_this_machine, CallerLocality}`, `RequestMetadata::over_http_from`, `isThisMachineOrigin` in tddy-workspace-web | gates answer/decline; tests build LAN/loopback metadata; web shows the "answer from this machine" message | change the locality rule, add transports, or re-implement the origin check |

## Draft PR contract

The first push publishes `operator_prompts.proto` (generated code), `PromptReply`, the new registry
methods and `PromptEvent` (bodies `TODO(operator-prompt-store)`), the `operator_prompt_store.rs`
service skeleton, the web hooks' signatures, and the failing tests below.

## Green wave

**Wave:** 2 of 4
**Greenable independently:** no — `a_non_local_answer_is_refused_and_the_prompt_stays_answerable` needs n1's locality rule to refuse
**Concurrent with:** none
**Blocks:** n3 (its vault prompt is answered through the store), n4 (it extends the store to peers)

    n1 ⇒ n2 ⇒ n3, n4      n3 ⇒ n5      n4 ⇒ n5

## Affected packages

[`tddy-service`](../../packages/tddy-service/), [`tddy-host-service`](../../packages/tddy-host-service/),
[`tddy-screen-sharing`](../../packages/tddy-screen-sharing/), [`tddy-daemon`](../../packages/tddy-daemon/),
[`tddy-hosts-web`](../../packages/tddy-hosts-web/), [`tddy-web`](../../packages/tddy-web/),
[`tddy-session-web`](../../packages/tddy-session-web/), [`tddy-client-web`](../../packages/tddy-client-web/) (generated client, testkit double, `isThisMachineOrigin`),
[`tddy-session-lifecycle`](../../packages/tddy-session-lifecycle/) (the notice's word for a declined prompt),
[`tddy-workspace-web`](../../packages/tddy-workspace-web/) (re-exports `isThisMachineOrigin` from its new home)

## Summary

The operator answers prompts through a session-bound store on the daemon that serves their UI, in
plaintext over the local link only. This node builds it for the serving daemon's own prompts and moves
the SSH-key passphrase surfaces onto it.

## Scope

- [ ] `operator_prompts.proto` + generated Rust/TS
- [ ] Registry: plaintext answer, decline, issued+resolved feed; `PromptReply` through the three consumers
- [ ] `OperatorPromptService` (feed primed + followed, answer, decline), operator-only, local-only answers
- [ ] Mounted on HTTP and Desktop IPC
- [ ] Start form, inbox item, add-key answer this daemon's prompts through the store; close on resolution; LAN message

## Technical changes

### State A

`StreamHostPrompts` emits issued prompts only (`host_prompt_stream.rs`); the browser reaches even its
serving daemon over LiveKit and encrypts every answer (`encryptForHost.ts`); `AnswerHandoff =
oneshot::Receiver<Vec<u8>>` (ciphertext); no decline exists — a dismissed dialog lets the prompt expire.

### State B

The serving daemon's store primes the operator's outstanding prompts, then streams issued and
resolved events; a local answer is handed as `PromptReply::Plaintext` straight to the waiting
consumer; a decline resolves `Declined` and ends the wait at once.

### Delta

| Package | Change |
|---|---|
| tddy-service | new `operator_prompts.proto`; `build.rs` redacted Debug entry |
| tddy-host-service | `host_prompts/reply.rs`, registry methods + `PromptEvent`, `operator_prompt_store.rs`, `askpass/endpoint.rs`, `host_messages.rs` |
| tddy-screen-sharing | `host_desktop_sign_in.rs` reply match |
| tddy-daemon | service mount (HTTP + IPC) |
| tddy-hosts-web | `useOperatorPrompts.ts`, `useOperatorPromptAnswer.ts`, `HostAddKeyAction.tsx`, `HostPassphraseDialog.tsx` |
| tddy-web | `HostStartPassphrasePrompt.tsx` |
| tddy-session-web | `PendingPassphraseItem.tsx` |

## Testing plan

Rust RPC tests over an in-memory registry with injected metadata (local vs LAN) and real token
resolution, like `host_prompts_principal_rpc.rs`; registry unit tests on paused time; Cypress component
specs with an in-memory `OperatorPromptService` backend (`mountWithRpc` + `anInMemoryRpcBackend`), with
`crypto.subtle` removed from the window to prove no Web Crypto is used.

## Acceptance tests

| Test | File | Validates |
|---|---|---|
| `the_feed_is_primed_with_the_callers_outstanding_prompts_only` | `packages/tddy-host-service/tests/operator_prompt_store_rpc.rs` | ownership + priming + follow |
| `the_feed_reports_each_resolution_answered_expired_withdrawn_declined` | same | retraction (resolution carries the daemon id) |
| `a_local_plaintext_answer_reaches_the_waiting_operation_once` | same | `PromptReply::Plaintext`, single use |
| `a_non_local_answer_is_refused_and_the_prompt_stays_answerable` | same | n1 rule (`PermissionDenied`); not consumed |
| `an_agents_token_can_neither_read_the_feed_nor_answer` | same | principal (feed, answer, decline) |
| `a_decline_ends_the_waiting_operation_at_once_and_resolves_it_declined` | same | `PromptReply::Declined` at once |
| `a_prompt_of_another_daemon_is_not_answered_here` | same | `Unimplemented` until n4; untouched |
| `desktop_ipc_is_this_machine_too` | same | guard: Desktop IPC answers |
| `a_plaintext_answer_needs_no_decryption_and_a_declined_prompt_refuses` | `packages/tddy-host-service/tests/askpass_prompt_rpc.rs` | askpass consumer |
| `the_answer_and_the_token_never_reach_a_debug_line` | `packages/tddy-service/src/operator_prompts_redacted_debug.rs` (tests) | redaction (passes: written with the surface) |
| `the_start_forms_dialog_answers_through_the_store_without_web_crypto` (+ cancel declines, withdrawn closes) | `packages/tddy-web/cypress/component/CreateSessionPassphraseStoreAcceptance.cy.tsx` | start form |
| `the_inbox_unlock_key_item_answers_through_the_store_and_closes_when_resolved` (+ expired closes) | `packages/tddy-session-web/cypress/component/SessionPendingPassphraseStoreAcceptance.cy.tsx` | inbox + close |
| `add_key_answers_this_daemons_prompt_through_the_store` (+ withdrawn closes) | `packages/tddy-hosts-web/cypress/component/HostAddKeyStoreAcceptance.cy.tsx` | add-key |
| `a_lan_origin_sees_the_prompt_and_is_told_to_answer_from_this_machine` | same | LAN message (`operator-prompt-this-machine-only`) |

Test support written with the contract: `anOperatorPromptStore()` in `tddy-client-web/testkit` (an
in-memory `OperatorPromptService`), `servingInstanceId` on the clients-port double and on
`tddy-hosts-web`'s mount overrides.

## TODO

- [x] Record initial discovery (`2026-12-20-vault-prompt-operator-prompt-store-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (orchestrator, operator AFK)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code (single green slice: store service, registry
  surface, three consumers, daemon mount, three web surfaces; rebased onto n1 green head c6948a6d)
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete (one Red→Green pass; no residue)
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
  (host-service 24 suites incl. 8 store + askpass; service incl. redaction; screen-sharing;
  daemon — 3 LiveKit-port conflicts on the shared host, each green on retry; hosts-web, web and
  session-web store specs 8/8 under Xvfb; client-web 195 + workspace-web signin unit green;
  clippy -p on the four Rust packages clean; cargo fmt clean)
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

- **A new service, not new methods on `HostService`** — `HostService` is routed per host over LiveKit
  and forwarded by `daemon_instance_id`; the store is the serving daemon's own, reached over
  same-origin `/rpc` and IPC.
- **Session-bound** = bound to the caller's operator credential: the feed shows that GitHub user's
  prompts and lives as long as the UI's stream; nothing secret is held between calls.
- **Plaintext handoff** instead of self-encryption — encrypting under our own key only to decrypt it a
  line later adds a failure mode and no protection.
- **Decline** (planner, approved in the PRD) so a dismissed dialog stops the operation at once.
- **Contract refinements (pass 2):** `PromptEvent::Resolved` carries `issued_for`, so a feed shows
  each operator only their own resolutions; a resolution is `Declined`, not `Cancelled`, when the
  operator turned the prompt down (`PromptResolution::Declined`, and the inbox notice's word for it);
  an answer naming another daemon is `Unimplemented` until n4; `operator_prompts.proto` is generated
  in its own scratch directory (prost writes a module per imported package, which would overwrite
  `host.rs`); `isThisMachineOrigin` moves from `tddy-workspace-web` down to `tddy-client-web` in
  green, since `tddy-hosts-web` does not depend on `tddy-workspace-web`.

## Technical debt & production readiness

## Refactoring needed

## Validation results
