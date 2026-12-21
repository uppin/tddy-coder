# Changeset: A session start asks for a locked vault's passphrase, and waits

**Date**: 2026-12-20
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — six Rust crates (tddy-credentials, tddy-github, tddy-accounts, tddy-host-service, tddy-agent-launch, tddy-session-lifecycle) plus protos and two web packages; a restructure prerequisite (the backoff moves crates); concurrency (start deadline, cancel, a throttle shared with `UnlockVault`)
**Snapshot mode:** full

## Initial Discovery

See [`2026-12-20-vault-prompt-unlock-gate-initial-discovery.md`](./2026-12-20-vault-prompt-unlock-gate-initial-discovery.md).

## Prerequisites

- **Restructure prerequisite (own commit, before green, implements nothing):** move
  `tddy-github/src/auth_service/vault/backoff.rs` (`PassphraseBackoff`) and `UnlockThrottle`
  (`auth_service/vault.rs:35-83`) into `tddy-credentials/src/unlock_throttle.rs`, with the auth service
  holding an `Arc<UnlockThrottle>` it shares. Done with the restructure engine where it can; any refused
  move is asked about first (`code-restructuring`).
- [2026-11-26-vault-rs-over-the-file-length-budget.md](../todo/2026-11-26-vault-rs-over-the-file-length-budget.md) — **during**: `tddy-credentials/src/vault.rs` gains no line; open-without-slot lives in a new `sessions/prompt_open.rs` submodule (it needs `SessionVaults`' private fields), so `sessions.rs` (1498) grows by its `mod` line only.
- [2026-10-05-keyring-sync-single-subject-only.md](../todo/2026-10-05-keyring-sync-single-subject-only.md) — **during (note)**: a prompt can open a second subject's vault, which stops credential sync while both are open; stated in the feature doc, not fixed here.
- `packages/tddy-agent-launch/docs/code-issues/complexity-svc-start-session-core-start-session-core.md` — **during**: the gate is **one call** in `start_here_body` into a new module `start_vault_unlock.rs`; `svc_start_session_core.rs` (477) grows by that call.
- `session_acting_identity.rs` (753, no record) — not touched here (n5 changes the github-token handler).
- [2026-09-24-keyring-store-deferred-oversized-file-splits.md](../todo/2026-09-24-keyring-store-deferred-oversized-file-splits.md) — **during**: `auth_service.rs` (1086) shrinks with the throttle move.
- [2026-10-17-clone-passphrase-prompt-verification-gaps.md](../todo/2026-10-17-clone-passphrase-prompt-verification-gaps.md) — **reference**: the peer start is proven over the in-memory forward, not a real LiveKit room (same gap).

## Related documentation

- PRD: [`docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-unlock-gate.md`](../../ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-unlock-gate.md)
- Feature: [session-auth.md](../../ft/daemon/session-auth.md), [session-notifications.md](../../ft/daemon/session-notifications.md), [clone-ssh-passphrase.md](../../ft/daemon/clone-ssh-passphrase.md)

## Responsibility

- `tddy-credentials`:
  - `unlock_throttle.rs` (moved): `UnlockThrottle { turn().await, allow(login), record(login, &Result) }`, `PassphraseBackoff`.
  - `sessions/prompt_open.rs`: `SessionVaults::open_from_prompt(&self, subject, &SecretString) -> Result<(), VaultError>` — Argon2 open outside the lock, then `seal_pending` + `register` under `transitions`, **no** `add_unlock_slot`.
- `tddy-github`: the auth service takes the shared `Arc<UnlockThrottle>`; behaviour unchanged.
- `tddy-accounts`: new `vault_gate.rs` —
  - `#[async_trait] pub trait VaultPassphraseAsker { async fn ask(&self, request: VaultPassphraseRequest<'_>) -> AskpassOutcome; }`;
  - `VaultPassphraseRequest { operator, daemon_label, wait: PromptWait, about: VaultPromptAbout, attempt: u8 }`, `VaultPromptAbout { session_id: Option<String>, operation: VaultOperation }`, `pub enum VaultOperation { SessionStart }` (n5 adds more);
  - `pub enum VaultPrompting<'a> { FailFast, AskOperator { operator, asker, wait, about } }`;
  - `pub async fn settle_vault(vaults: &SessionVaults, throttle: &UnlockThrottle, subject: &str, prompting: VaultPrompting<'_>) -> Result<(), VaultRefusal>` — Open → `Ok`; Uninitialized → refusal, no prompt; Locked + FailFast → refusal; Locked + AskOperator → ask, `open_from_prompt` through the throttle, up to `MAX_VAULT_PASSPHRASE_TRIES = 3` re-asking "that passphrase did not open it"; `VaultRefusal { Locked, Uninitialized, WrongPassphrase, Cancelled, Expired, Throttled(retry_after), Unavailable(..) }` with operator-facing texts naming the vault and the daemon.
- `tddy-host-service`: `PromptKind::VaultPassphrase`; `PendingPrompt.context` generalised to a kind-agnostic `PromptAbout { session_id, operation: PromptOperation::{Key(KeyOperation), Vault(VaultOperation)} }` (new module `host_prompts/about.rs`); `impl VaultPassphraseAsker for AskpassEndpoint` (new `askpass/vault_passphrase.rs`) — answer bytes → UTF-8 → `SecretString`, zeroed.
- `tddy-service` protos: `HOST_PROMPT_KIND_VAULT_PASSPHRASE = 4`; `HOST_PROMPT_OPERATION_VAULT_SESSION_START = 7`; activity.proto `PASSPHRASE_OPERATION_VAULT_SESSION_START` and `PassphraseNotice.kind`; session.proto `STEP_VAULT_UNLOCK = 8`.
- `tddy-agent-launch`: new `start_vault_unlock.rs` — `StartVaultAsker` (the `StartKeyAsker` shape: `KEY_PROMPT_MARGIN`, `Within(left)`, cancel select, `StartStep::VaultUnlock` phase) and `settle_the_start_vault(..)`, called once in `start_here_body` before the CLI/tool dispatch for AgentCli and tool launches; prompting built like `start_prompting` (orchestrator session id for an agent-tool start, none for a form start).
- `tddy-session-lifecycle`: `PassphraseNoticePublisher` texts by kind ("waits for your credential vault passphrase on <daemon>", "🔐 Session … ").
- `tddy-tool-engine`: `progress_fold.rs` maps `vault_unlock`.
- `tddy-web`: `HostStartPassphrasePrompt.tsx` renders the vault kind ("Unlock the credential vault on <daemon>").
- `tddy-session-web`: `PendingPassphraseItem.tsx` renders "Unlock vault" for the vault kind.

## Boundaries

- Does not gate mid-session reads, resumes or the work-queue tools (n5).
- Does not follow peers' feeds or encrypt for peers (n4): a peer's vault prompt reaches the operator
  through today's per-host path until n4.
- Does not create a vault (UNINITIALIZED stays a refusal, operator 2026-12-20) or hand out an unlock slot.
- Does not change `UnlockVault`'s behaviour beyond sharing the throttle.

## Placement

**Streak:** `#vault-prompt` — n3 of 5
**Unit:** stack `loopback-secret-transport` — position 3 of 5 (n1 · n2 · **n3** · n4 · n5)
**Base:** `feature/vault-prompt/operator-prompt-store` (n2)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** answered through n2's store (`PromptReply::Plaintext`, `OperatorPromptService`), and n2 sits on n1.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` loopback-secret-transport | `require_this_machine` | inherited through n2's answer RPC | touch the locality rule |
| `n2` operator-prompt-store | `OperatorPromptService`, `PromptReply`, `answer_plaintext`/`decline`, `PromptEvent`, `useOperatorPrompts`/`useOperatorPromptAnswer` | tests answer the vault prompt through the store; dialogs render the new kind through n2's hooks | change the store's RPCs, the reply type or the hooks' signatures |

## Draft PR contract

The first push publishes the restructure-prerequisite commit's target shapes (`unlock_throttle.rs`
re-export), `open_from_prompt`, `vault_gate.rs` (trait, request, prompting, `settle_vault`, refusal),
`PromptKind::VaultPassphrase`, `PromptAbout`, the proto values, `start_vault_unlock.rs` (bodies
`TODO(vault-unlock-gate)`), and the failing tests below.

## Green wave

**Wave:** 3 of 4
**Greenable independently:** no — `the_start_proceeds_once_the_vault_prompt_is_answered_through_the_store` answers through n2's store
**Concurrent with:** n4
**Blocks:** n5 (its mid-session gate reuses `settle_vault` and the vault asker)

    n1 ⇒ n2 ⇒ n3, n4      n3 ⇒ n5      n4 ⇒ n5

## Affected packages

[`tddy-credentials`](../../packages/tddy-credentials/), [`tddy-github`](../../packages/tddy-github/),
[`tddy-accounts`](../../packages/tddy-accounts/), [`tddy-host-service`](../../packages/tddy-host-service/),
[`tddy-service`](../../packages/tddy-service/), [`tddy-agent-launch`](../../packages/tddy-agent-launch/),
[`tddy-session-lifecycle`](../../packages/tddy-session-lifecycle/), [`tddy-daemon-kernel`](../../packages/tddy-daemon-kernel/) (notice type),
[`tddy-tool-engine`](../../packages/tddy-tool-engine/), [`tddy-web`](../../packages/tddy-web/), [`tddy-session-web`](../../packages/tddy-session-web/),
[`tddy-daemon-auth`](../../packages/tddy-daemon-auth/) (shared-backoff test), [`tddy-session-activity`](../../packages/tddy-session-activity/) (notice kind on the wire),
[`tddy-desktop`](../../packages/tddy-desktop/) (test support constructs the notice), [`tddy-client-web`](../../packages/tddy-client-web/) (generated code)

## Summary

A start on a daemon whose credential vault is locked asks the session's owner for the vault
passphrase and waits, as it does for a locked SSH key; the answer opens the vault without an unlock
slot until it goes idle or the daemon restarts.

## Scope

- [x] Restructure prerequisite: throttle + backoff into tddy-credentials, shared with `UnlockVault`
- [x] `open_from_prompt` (no slot)
- [x] `settle_vault` with three tries, cancel/decline/expiry, uninitialized refusal
- [x] Vault prompt kind, kind-agnostic prompt context, vault asker on the askpass endpoint
- [x] Start gate + `vault_unlock` start step, orchestrator routing
- [x] Inbox notice + start form + inbox item render the vault kind

## Technical changes

### State A

Locked → `AccountsError::Locked`; provider route fails `failed_precondition`; identity pins
`PinnedAccount::Refused`; a Coder target's credentials fail `VaultLocked`. `UnlockVault` alone can
open a vault, always minting a slot; its backoff is private to the auth service.

### State B

`start_here_body` settles the vault first: a locked one is prompted for, opened slot-less through the
shared throttle, and every later read in the start finds it open.

### Delta

| Package | Change |
|---|---|
| tddy-credentials | `unlock_throttle.rs` (moved in), `sessions/prompt_open.rs` |
| tddy-github | `auth_service/vault.rs` uses the shared throttle; `backoff.rs` removed |
| tddy-accounts | `vault_gate.rs` |
| tddy-host-service | `host_prompts/about.rs`, `PromptKind::VaultPassphrase`, `askpass/vault_passphrase.rs`, `host_prompt_stream.rs` kind mapping |
| tddy-service | host.proto, activity.proto, session.proto values |
| tddy-daemon-kernel | `PassphraseNotice` carries the kind / generalised operation |
| tddy-agent-launch | `start_vault_unlock.rs`; one call in `svc_start_session_core.rs` |
| tddy-session-lifecycle | `passphrase_notices.rs` texts by kind |
| tddy-tool-engine | `progress_fold.rs` |
| tddy-web, tddy-session-web | vault kind copy |

## Testing plan

Acceptance at the start's seam with a real `SessionVaults` over a temp `auth_storage` (a vault created
under a known passphrase, then locked), the real registry and askpass endpoint, answers through the
n2 store's registry API, paused time for expiry; `settle_vault` unit tests with a scripted asker;
`open_from_prompt` unit tests counting slots; a shared-backoff test across the prompt and
`UnlockVault`; a log-capture assertion that the passphrase never appears; Cypress for the two surfaces.

## Acceptance tests

| Test | File | Validates |
|---|---|---|
| `a_start_on_a_locked_vault_raises_one_vault_prompt_and_reports_vault_unlock` | `packages/tddy-agent-launch/tests/start_vault_unlock_acceptance.rs` | prompt + step |
| `the_start_proceeds_once_the_vault_prompt_is_answered_through_the_store` | same | slot-less open, start completes |
| `a_wrong_passphrase_is_asked_again_and_the_third_fails_naming_the_vault_and_daemon` | same | tries |
| `cancelling_the_start_or_declining_ends_the_wait_at_once_and_withdraws_the_prompt` | same | cancel/decline |
| `an_unanswered_vault_prompt_fails_the_start_before_its_deadline` | same | expiry vs deadline |
| `an_uninitialized_vault_fails_the_start_without_a_prompt` | same | scope rule |
| `an_agent_tool_start_asks_in_the_orchestrators_inbox` | same | routing |
| `no_passphrase_reaches_a_log_an_error_or_a_response` | same | secrecy |
| `opening_from_a_prompt_mints_no_unlock_slot_and_seals_a_waiting_login` | `packages/tddy-credentials/src/sessions/prompt_open.rs` (tests) | no slot |
| `a_wrong_passphrase_from_a_prompt_leaves_the_vault_locked_and_the_login_waiting` | same | wrong answer changes nothing |
| `wrong_passphrases_through_the_prompt_and_unlock_vault_share_one_backoff` | `packages/tddy-daemon-auth/tests/vault_backoff_shared_acceptance.rs` | one throttle |
| `settle_vault_on_an_open_vault_asks_nobody` | `packages/tddy-accounts/src/vault_gate.rs` (tests) | no-op |
| `a_vault_prompt_in_the_inbox_names_the_vault_and_the_daemon` | `packages/tddy-session-lifecycle/tests/passphrase_notices_acceptance.rs` | notice text/kind |
| `the_start_form_asks_to_unlock_the_vault_on_the_named_daemon` | `packages/tddy-web/cypress/component/CreateSessionVaultUnlockAcceptance.cy.tsx` | form |
| `the_inbox_shows_unlock_vault_and_answers_it_through_the_store` | `packages/tddy-session-web/cypress/component/SessionPendingVaultPassphraseAcceptance.cy.tsx` | inbox |

## TODO

- [x] Record initial discovery (`2026-12-20-vault-prompt-unlock-gate-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Restructure prerequisite — move the unlock throttle into tddy-credentials (own commit)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (orchestrator, operator AFK)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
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

- **Operation-driven trigger, LOCKED only, no slot** (operator 2026-12-20).
- **Shared throttle** (planner, approved in the PRD): a second, unthrottled guessing path would defeat
  `UnlockVault`'s backoff.
- **One gate before dispatch** rather than at each read: the Coder target's credentials are the first
  vault read and precede the SSH gates; gating once keeps the start's later reads unchanged.
- **`VaultOperation` lives in tddy-accounts, prompt types reuse tddy-ssh-key's `PromptWait` /
  `AskpassOutcome`** — they are the generic prompt vocabulary already; renaming them is out of scope.
- **No key derivation from GitHub tokens** — the passphrase is the only key material (memory: OAuth
  tokens change per login).
- **Contract refinements (pass 2):**
  - Proto numbers: `HOST_PROMPT_OPERATION_VAULT_SESSION_START = 8` and
    `PASSPHRASE_OPERATION_VAULT_SESSION_START = 8` (7 is `TARGET_CONNECTION`). `PassphraseNotice.kind`
    is a new `activity.PassphraseKind` enum (field 6) — activity.proto cannot import host.proto.
  - The throttle's **target shape** is published in `tddy-credentials/src/unlock_throttle.rs` with
    `todo!` bodies and errors of its own (`Throttled { retry_after }`, `ThrottleStopped`) instead of
    `tddy_rpc::Status`, which tddy-credentials does not depend on; tddy-github maps them. Green's
    first commit (the restructure prerequisite) deletes the stubs and moves the bodies in, by the
    engine where it can. tddy-credentials gains `tokio` (`sync` only, already in the tree) for the
    semaphore. `AuthServiceImpl::with_unlock_throttle(Arc<UnlockThrottle>)` is the sharing seam.
  - `settle_vault` also takes the daemon's label, so every refusal names it; `VaultRefusal` is
    `{ owner, daemon_label, reason: VaultRefusalReason }` with `status()`; cancel and decline are
    `Refused(reason)`.
  - The shared-backoff test lives in **tddy-daemon-auth**, whose harness already drives
    `UnlockVault` (tddy-github has none); the notice test joins the existing
    `passphrase_notices_acceptance.rs` and its harness.
  - The kernel `PassphraseNotice` gains `kind: PassphraseKind` (default `SshKey`) in the contract,
    so the notice test can name it; every notice is a key's until green.
  - `PendingPrompt.context` stays key-typed in the contract; green generalises it to `PromptAbout`.
    The tests observe a vault prompt through the operator's feed and the vault asker, never through
    the context type.
  - Two exhaustive matches take their one-line planned arms now (`progress_fold` →
    `vault_unlock`, `wire_kind` → `VaultPassphrase`).
  - The start gate's surface is `StartVault { vaults, throttle, daemon_label }`,
    `start_vault_prompting(req, operator, asker)` and `settle_the_start_vault(..)`; green calls it
    once in `start_here_body`.

## Technical debt & production readiness

## Refactoring needed

## Validation results
