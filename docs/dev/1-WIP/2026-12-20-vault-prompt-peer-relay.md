# Changeset: Peers' prompts come to your own daemon, which encrypts your answer for them

**Date**: 2026-12-20
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — host.proto + operator_prompts.proto contract changes, concurrency (following N peer feeds, keepalive, re-subscription), a new production RSA-OAEP encryption path and a persisted pin store, removal of the browser crypto across two web packages
**Snapshot mode:** full

## Initial Discovery

See [`2026-12-20-vault-prompt-peer-relay-initial-discovery.md`](./2026-12-20-vault-prompt-peer-relay-initial-discovery.md).

## Prerequisites

- [2026-10-21-desktop-sign-in-pins-the-advertised-fingerprint.md](../todo/2026-10-21-desktop-sign-in-pins-the-advertised-fingerprint.md) — ✅ **RESOLVED HERE**: the browser pins nothing; the daemon pins the fingerprint it computes from the key bytes.
- [2026-10-21-host-prompt-offered-auth-methods-is-never-sent.md](../todo/2026-10-21-host-prompt-offered-auth-methods-is-never-sent.md) — ✅ **RESOLVED HERE**: field 8 removed with `reserved 8;` while `HostPromptEvent` changes.
- [2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md](../todo/2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md) (`abort=false`: a cancelled IPC call never reaches the peer) — **during**: a decline is an explicit forwarded RPC, not a cancelled call, so it does not depend on abort propagation.
- [2026-09-23-a-learned-peer-signing-key-is-never-revoked.md](../todo/2026-09-23-a-learned-peer-signing-key-is-never-revoked.md) — **reference**: the prompt-key pin store is separate from the signing-key directory and has an explicit change path.
- [2026-10-17-clone-passphrase-prompt-verification-gaps.md](../todo/2026-10-17-clone-passphrase-prompt-verification-gaps.md) — **during**: peers are proven over the in-memory forward on a paused clock, not a real LiveKit room; the entry is extended with this node's paths.
- `packages/tddy-host-service/docs/code-issues/oversized-file-host-tooling.md` — not touched.
- `host.proto` (972) — fields added in place; no new messages beyond the resolution enum.

## Related documentation

- PRD: [`docs/ft/web/1-WIP/PRD-2026-12-20-vault-prompt-peer-relay.md`](../../ft/web/1-WIP/PRD-2026-12-20-vault-prompt-peer-relay.md)
- Feature: [hosts-screen-add-key.md](../../ft/web/hosts-screen-add-key.md), [projects-screen-multi-host.md](../../ft/web/projects-screen-multi-host.md), [insecure-origin-constraints.md](../../../packages/tddy-web/docs/insecure-origin-constraints.md)

## Responsibility

- `tddy-service` / `host.proto`: `HostPromptEvent` gains `bool heartbeat = 11` and
  `HostPromptResolution resolution = 12` (a frame for a prompt's resolution); `reserved 8`.
  `AnswerHostPromptRequest` gains `bool decline = 5` (no answer bytes with it).
- `tddy-service` / `operator_prompts.proto`: `OperatorPrompt` gains `host_key_fingerprint` and
  `HostKeyStanding standing` (FIRST_SIGHT, MATCHES, CHANGED, MISMATCHED); new
  `ConfirmPeerHostKey(ConfirmPeerHostKeyRequest{session_token, daemon_instance_id, fingerprint, step})`
  — two steps, local-only.
- `tddy-host-service`:
  - `host_prompt_stream.rs`: the pump sends a heartbeat every 10 s and each resolution.
  - new `peer_prompt_follow.rs`: while an operator's store feed is open, follow `StreamHostPrompts` of
    every eligible peer with **that operator's token** (forwarded, as today), merge into the feed with
    the peer's id, re-follow an ended feed with backoff, drop a peer's prompts when its feed ends and
    its prompts expire.
  - new `answer_encryption.rs`: `encrypt_for_host(spki_der, plaintext) -> Result<Vec<u8>, ..>`
    (RSA-OAEP SHA-256), lifted from `test_util.rs::encrypt_for_host` into production.
  - new `host_key_pins.rs`: `HostKeyPins` persisted (0600) under the tddy data dir, per peer
    `daemon_instance_id`: pin on first sight, standing per prompt, change released by two confirmations.
  - `operator_prompt_store.rs`: answers and declines for a peer's prompt — check standing, encrypt
    under that prompt's key, forward `AnswerHostPrompt` (decline forwarded with `decline = true`).
  - `service/prompts.rs`: `AnswerHostPrompt` honours `decline`.
- `tddy-screen-sharing`: the desktop credentials prompt answered through the store (no change to its
  decrypting consumer beyond n2's reply type).
- `tddy-hosts-web`: delete `encryptForHost.ts`, `hostKeyFingerprint.ts`, `hostKeyPinning.ts`,
  `subtleCrypto.ts`, `useHostPromptAnswer.ts` (and their tests); `HostDesktopSignInDialog.tsx` /
  `HostDesktopOverlay.tsx` and every dialog answer through `useOperatorPromptAnswer`; a changed-key
  confirmation in the dialog via `ConfirmPeerHostKey`.
- `tddy-web`, `tddy-session-web`: peers' prompts read from `useOperatorPrompts` (no per-host feed).
- Docs: `insecure-origin-constraints.md` loses the Web Crypto section (via the changeset).

## Boundaries

- Does not add prompt kinds or vault behaviour (n3) or mid-session triggers (n5).
- Does not change who may answer (operator principal, GitHub user) or how a peer decrypts.
- Does not make the trust model cryptographically authenticated: pinning makes a substitution visible,
  as today, now in the daemon.

## Placement

**Streak:** `#vault-prompt` — n4 of 5
**Unit:** stack `loopback-secret-transport` — position 4 of 5 (n1 · n2 · n3 · **n4** · n5)
**Base:** `feature/vault-prompt/vault-unlock-gate` (n3)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** extends n2's store; sits above n3 only because the stack is linear (**flattened**: n3 and n4 are independent, both wave 3; n4 cannot merge before n3).

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` loopback-secret-transport | `require_this_machine` | `ConfirmPeerHostKey` is local-only | change the rule |
| `n2` operator-prompt-store | `OperatorPromptService`, `PromptEvent`, `PromptReply`, web hooks | adds peers to the feed and the answer path | change the local store's behaviour |

**This node owns flipping one interim behaviour of n2.** n2 answers `AnswerOperatorPromptRequest` and
`DeclineOperatorPromptRequest` naming another daemon's `daemon_instance_id` with `Code::Unimplemented`,
pinned by `a_prompt_of_another_daemon_is_not_answered_here`
(`packages/tddy-host-service/tests/operator_prompt_store_rpc.rs`). That test is deliberately
interim: this node's green **replaces** it with the forwarding tests below
(`an_answer_reaches_the_peer_only_encrypted_under_its_published_key`,
`a_decline_reaches_the_peer_and_ends_its_operation_at_once`) and deletes it in the same commit. A
green that finds it still red against forwarding code has found this note, not a regression.
| `n3` vault-unlock-gate | `PromptKind::VaultPassphrase`, `PromptAbout` | none behaviourally (flattened); peer vault prompts flow through generically | add vault behaviour |

## Draft PR contract

The first push publishes the proto fields, `ConfirmPeerHostKey`, `peer_prompt_follow.rs`,
`answer_encryption.rs`, `host_key_pins.rs` (bodies `TODO(peer-prompt-relay)`), and the failing tests
below. The web deletions happen in green.

## Green wave

**Wave:** 3 of 4
**Greenable independently:** no — `a_peers_prompt_appears_in_the_operators_feed_naming_the_peer` needs n2's store
**Concurrent with:** n3
**Blocks:** n5 (its peer end-to-end answers a peer's vault prompt from the local UI)

    n1 ⇒ n2 ⇒ n3, n4      n3 ⇒ n5      n4 ⇒ n5

## Affected packages

[`tddy-service`](../../packages/tddy-service/), [`tddy-host-service`](../../packages/tddy-host-service/),
[`tddy-daemon-kernel`](../../packages/tddy-daemon-kernel/) (forward idle handling, if the heartbeat needs it),
[`tddy-screen-sharing`](../../packages/tddy-screen-sharing/), [`tddy-daemon`](../../packages/tddy-daemon/) (pin store path wiring),
[`tddy-hosts-web`](../../packages/tddy-hosts-web/), [`tddy-web`](../../packages/tddy-web/), [`tddy-session-web`](../../packages/tddy-session-web/),
[`tddy-client-web`](../../packages/tddy-client-web/) (generated TS and the store double), [`tddy-rust-typescript-tests`](../../packages/tddy-rust-typescript-tests/) (generated TS)

## Summary

The serving daemon follows its peers' prompt feeds for the operator, encrypts each answer for the
peer that raised it, pins peers' prompt keys, and the browser stops doing cryptography.

## Scope

- [ ] Heartbeat + resolution frames on `StreamHostPrompts`; `reserved 8`
- [ ] Store follows peers with the operator's token; keepalive; re-follow
- [ ] Production RSA-OAEP encryption; forward answer and decline
- [ ] Daemon-side pin store with two-step change confirmation; mismatch refused
- [ ] Desktop credentials through the store
- [ ] Browser crypto, pinning and per-host prompt feeds removed

## Technical changes

### State A

Peers' prompts reach the browser over LiveKit per host; the browser encrypts and pins; a forwarded
`StreamHostPrompts` dies after 30 s silent; production Rust has no RSA encryption.

### State B

One feed per operator on the serving daemon, merging its own and its peers' prompts; answers for peers
are encrypted by the serving daemon under pinned keys and forwarded; the browser only renders.

### Delta

| Package | Change |
|---|---|
| tddy-service | host.proto fields/reserved; operator_prompts.proto standing + ConfirmPeerHostKey |
| tddy-host-service | `host_prompt_stream.rs`, `peer_prompt_follow.rs`, `answer_encryption.rs`, `host_key_pins.rs`, `operator_prompt_store.rs`, `service/prompts.rs` |
| tddy-screen-sharing | answered via store |
| tddy-daemon | pin store wiring |
| tddy-hosts-web | crypto/pinning files deleted; dialogs via store |
| tddy-web, tddy-session-web | peers via store |

## Testing plan

RPC tests with two in-process daemons over the existing scripted in-memory peer forward on a paused
clock (as the keep-alive acceptance tests do); unit tests for encryption (round trip with the host
keypair) and the pin store (temp dir, restart); Cypress for desktop sign-in and the changed-key
confirmation; a source-scan unit test proving no `crypto.subtle` remains in the prompt flows.

## Acceptance tests

| Test | File | Validates |
|---|---|---|
| `a_peers_prompt_appears_in_the_operators_feed_naming_the_peer` | `packages/tddy-host-service/tests/operator_prompt_store_peers_rpc.rs` | aggregation |
| `another_operators_peer_prompt_never_appears` | same | ownership |
| `a_silent_peer_feed_outlives_the_forward_idle_timeout` | same | heartbeat |
| `an_ended_peer_feed_is_followed_again` | same | re-follow |
| `an_answer_reaches_the_peer_only_encrypted_under_its_published_key` | same | encryption, peer decrypts |
| `a_changed_peer_key_blocks_answering_until_two_confirmations` | same | continuity |
| `a_prompt_whose_fingerprint_disagrees_with_its_key_is_refused` | same | mismatch |
| `a_decline_reaches_the_peer_and_ends_its_operation_at_once` | same | forwarded decline |
| `a_changed_key_confirmed_from_elsewhere_or_by_an_agent_is_refused_and_stays_blocked` | same | `ConfirmPeerHostKey` is local and operator-only: a LAN caller or an agent token gets `PermissionDenied` on both steps, the old pin and the CHANGED standing stay, answering stays blocked |
| `a_first_sighting_pins_the_peers_key` | same | answering a FIRST_SIGHT prompt leaves its key pinned |
| `pins_survive_a_restart_and_a_first_sighting_is_recorded` | `packages/tddy-host-service/src/host_key_pins.rs` (tests) | persistence |
| `encryption_round_trips_with_the_hosts_own_keypair` | `packages/tddy-host-service/src/answer_encryption.rs` (tests) | OAEP SHA-256 |
| `a_key_that_is_not_a_public_key_is_refused` | same | bad key → `NotAPublicKey` |
| `a_change_is_pinned_only_by_both_confirmations_in_order` | `packages/tddy-host-service/src/host_key_pins.rs` (tests) | step 2 before 1 refused; step 1 pins nothing |
| `a_fingerprint_that_is_not_the_keys_own_is_mismatched_and_pins_nothing` | same | mismatch |
| `a_desktops_credentials_prompt_is_answered_through_the_store` | `packages/tddy-hosts-web/cypress/component/HostDesktopSignInStoreAcceptance.cy.tsx` | desktop creds |
| `a_changed_host_key_is_shown_and_released_only_by_two_confirmations` | `packages/tddy-hosts-web/cypress/component/HostKeyChangedStoreAcceptance.cy.tsx` | UI continuity |
| `a_prompt_of_another_daemon_is_not_answered_here` (n2's, **removed** here) | `packages/tddy-host-service/tests/operator_prompt_store_rpc.rs` | interim `Unimplemented` superseded by forwarding |
| `no_prompt_flow_calls_web_crypto` | `packages/tddy-hosts-web/src/noBrowserCrypto.test.ts` | removal |

### Contract refinements (pass 2)

- **`reserved 8` lands with green, not the contract.** `offered_auth_methods` still has readers (the
  per-host Cypress feeds in tddy-hosts-web and tddy-web, the pump literal) that green deletes with the
  browser crypto, so the contract only **adds** fields: `HostPromptEvent.heartbeat = 11`,
  `HostPromptEvent.resolution = 12` with a new `HostPromptResolution` enum (UNSPECIFIED, ANSWERED,
  EXPIRED, CANCELLED, DECLINED), `AnswerHostPromptRequest.decline = 5`; `OperatorPrompt.host_key_fingerprint = 8`,
  `OperatorPrompt.standing = 9`, `HostKeyStanding` and `ConfirmPeerHostKey{Request,Response}`
  (`released`, `rejection_reason`).
- **Surface:** `answer_encryption::{encrypt_for_host, AnswerEncryptionError}`,
  `host_key_pins::{HostKeyPins{open, sight, confirm_change, pinned}, PinRefusal}`,
  `HostServiceImpl::with_host_key_pins` and `OperatorPromptService::confirm_peer_host_key`, all
  `TODO(peer-prompt-relay)`. The pump sets `heartbeat: false, resolution: 0` with a TODO.
  `peer_prompt_follow.rs` is **not** in the contract: it is private to the store, no test or crate
  names it, and an empty module would trip `dead_code` under clippy. Green creates it.
- **After step 2 the store issues that peer's outstanding prompts again as `MATCHES`.** This is how the
  dialog learns it may answer, and the web double does the same.
- **The store double** (`tddy-client-web/src/testkit/operatorPromptStore.ts`) carries
  `hostKeyFingerprint`/`standing` on a raised prompt, `answerBytes` on a received answer (a desktop
  credential is a protobuf, not text), and `confirmPeerHostKey` with `confirmations()`.
- **Test harness:** the peer is a second `HostServiceImpl` reached by an in-test `PeerForwarder` behind
  a real `CommonRoom`. It hands `StreamHostPrompts`/`AnswerHostPrompt` to the peer, counts follows on a
  `watch` channel, ends feeds on a `watch` generation, and can forge a fingerprint. Re-follow and idle
  tests run on a paused clock, which adds a `tokio` `test-util` dev-dependency to tddy-host-service.
- **Test locations:** Cypress dialog test ids `operator-prompt-key-changed` and
  `operator-prompt-confirm-key`. `no_prompt_flow_calls_web_crypto` scans tddy-hosts-web,
  tddy-session-web and tddy-web `src/` (tests and `gen/` excluded) and also asserts that the five
  modules are gone.

## TODO

- [x] Record initial discovery (`2026-12-20-vault-prompt-peer-relay-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (orchestrator, operator AFK; two tests added at review)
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

- **Store only; LAN refused; browser crypto removed** (operator 2026-12-20).
- **Accepted:** a peer's answer is plaintext in the serving daemon between the answer and its
  encryption (operator 2026-12-20). Never logged, never stored.
- **Heartbeat in-band** (a field on `HostPromptEvent`) rather than a new stream type, so an older peer
  still interoperates; the store re-follows an older peer whose feed times out.
- **Follow with the operator's token** — `operator_only` refuses relay principals, by design.

## Technical debt & production readiness

## Refactoring needed

## Validation results

Green 2026-12-21 (single-mode rebase onto n3 `d851de6`, PR base already correct):

- `cargo check -p tddy-host-service --tests`, `cargo clippy -p tddy-host-service --tests -- -D warnings`,
  `cargo check -p tddy-service -p tddy-daemon`: clean.
- `tddy-hosts-web` `bun run typecheck` and `bun test src/`: clean (32 pass, incl. `noBrowserCrypto`).
  `tddy-client-web` typecheck + tests: clean. `tddy-web` typecheck: clean. `tddy-session-web`
  typecheck carries 195 pre-existing errors in unrelated specs (screen-sharing/session mocks), none in
  prompt files or involving `host_pb`.
- Cypress component specs cannot run in this environment (no Xvfb); they run on CI.
- No local `cargo test` per node constraints; acceptance runs on CI via `#forcebuild`.
- Deviations recorded, not drift: `tddy-daemon-kernel` needed no change (the 10 s in-band heartbeat
  resets the 30 s forward idle timer); `tddy-screen-sharing` needed no change (its desktop-credential
  prompt was already store-answered in n2, and its consumer is untouched by the reply type);
  `tddy-daemon` needed no wiring change (`HostServiceImpl::new` opens the pins under the tddy data
  dir by default, `with_host_key_pins` overrides).
- The browser names the peer key's fingerprint nowhere in scanned sources: `operatorPromptKeyOf`
  (new `tddy-client-web` production module) is the single place the wire field is read; views carry
  it as `key: OperatorPromptKey`.
- Zero `TODO(peer-prompt-relay)` markers remain.

CI on the force-pushed head `e18542f1b` (two `#forcebuild` rounds; the first caught the fs-port
violation, fixed by routing the pin store through `tddy_fs::Fs` with `MemFs`-backed unit tests):
Rust tests 16039 run / 16039 passed / 0 failed (incl. all 9 `operator_prompt_store_peers_rpc`
acceptance tests and `fs_port`), Rust e2e 591 passed, Rust LiveKit e2e 83 passed, VM tests success,
CI workflow success (covers the web component specs Cypress could not run in this environment —
no Xvfb — and the `tddy-session-web` typecheck drift, which is pre-existing in unrelated specs).
