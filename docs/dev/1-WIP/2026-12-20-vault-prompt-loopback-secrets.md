# Changeset: A credential passphrase is accepted only from this machine

**Date**: 2026-12-20
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — four packages (tddy-rpc, tddy-connectrpc, tddy-coder, tddy-github) plus one web package; a contract change to `RequestMetadata` that exhaustive transport matches must absorb; a security policy
**Snapshot mode:** full

## Initial Discovery

See [`2026-12-20-vault-prompt-loopback-secrets-initial-discovery.md`](./2026-12-20-vault-prompt-loopback-secrets-initial-discovery.md).

## Prerequisites

- [2026-09-24-keyring-store-deferred-oversized-file-splits.md](../todo/2026-09-24-keyring-store-deferred-oversized-file-splits.md) — **during**: `tddy-github/src/auth_service.rs` (1086) gains nothing; the gate is one call at the top of the two handlers in `auth_service/vault.rs` (515).
- `tddy-rpc/src/message.rs` (92) and `tddy-connectrpc/src/router.rs` (194) are small; the locality rule goes in a **new module** `tddy-rpc/src/locality.rs`.
- No code-issue record names the files this node touches; `tddy-github` and `tddy-workspace-web` have none.

## Related documentation

- PRD: [`docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-loopback-secrets.md`](../../ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-loopback-secrets.md)
- Feature: [session-auth.md](../../ft/daemon/session-auth.md), [insecure-origin-constraints.md](../../../packages/tddy-web/docs/insecure-origin-constraints.md)

## Responsibility

- `tddy-rpc`: the **caller's locality** as a fact of every request.
  - `RequestMetadata` carries, for an HTTP request, the connection's peer address and whether the
    request carried a forwarding header — stamped by the receiving host, never read from the body.
    Constructor `RequestMetadata::over_http_from(peer: SocketAddr, forwarded: bool)`.
  - New `locality.rs`: `pub enum CallerLocality { ThisMachine, Elsewhere }`,
    `pub fn caller_locality(metadata: &RequestMetadata) -> CallerLocality` (exhaustive over
    `RequestTransport`: `InProcess`, `UnixSocket`, `Direct` and loopback `Http` without a forwarding
    header are `ThisMachine`; `LiveKit`, `Grpc`, `Pipe`, any other `Http` are `Elsewhere`), and
    `pub fn require_this_machine(metadata: &RequestMetadata, what: &str) -> Result<(), Status>` —
    `permission_denied` naming `what` and where it can be typed.
- `tddy-connectrpc`: `handle_rpc` reads `ConnectInfo<SocketAddr>` and the `Forwarded` /
  `X-Forwarded-For` headers and stamps `over_http_from`.
- `tddy-coder`: `web_server.rs` serves with connect info (`into_make_service_with_connect_info::<SocketAddr>`);
  new `serve_web_bundle_on(listener, ..)` serves on a listener the caller bound (the existing
  `serve_web_bundle_with_shutdown` binds, then delegates to it) — so a test needs no readiness wait.
- `tddy-github`: `UnlockVault` and `ResetVault` call `require_this_machine` **before** any
  derivation, throttle turn or backoff count.
- `tddy-workspace-web`: `CredentialVaultPrompt` shows the refusal instead of the passphrase field
  when the page is not on a loopback origin (`isThisMachineOrigin(origin)`; injected origin port,
  default `window.location.origin`).

## Boundaries

- Does not change `listen.web_host` or any bind: `/rpc` stays network-reachable for secret-free calls.
- Does not add the prompt store or touch host prompts (n2, n4).
- Does not gate `UnlockVncVault` (no handler exists).
- Does not trust any header to make a call local — headers can only make it **not** local.

## Placement

**Streak:** `#vault-prompt` — n1 of 5
**Unit:** stack `loopback-secret-transport` — position 1 of 5 (**n1** · n2 · n3 · n4 · n5)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** n2's answer RPC is gated by `require_this_machine`, and its tests exercise this node's locality behaviour.

## Dependencies

None — this node depends on no other node of the streak.

## Draft PR contract

The first push publishes `tddy-rpc/src/locality.rs` (`CallerLocality`, `caller_locality`,
`require_this_machine`, bodies `TODO(loopback-secret-transport)`), `RequestMetadata::over_http_from`
and its accessors, and the failing tests below. The handlers and the router are wired in green.

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test builds its own metadata or its own loopback server
**Concurrent with:** none in the streak (every other node needs this one)
**Blocks:** n2 (its non-local answer refusal exercises this node's rule)

    n1 ⇒ n2 ⇒ n3, n4      n3 ⇒ n5      n4 ⇒ n5

## Affected packages

- [`tddy-rpc`](../../packages/tddy-rpc/) — `message.rs`, new `locality.rs`
- [`tddy-connectrpc`](../../packages/tddy-connectrpc/) — `router.rs`
- [`tddy-coder`](../../packages/tddy-coder/) — `web_server.rs`
- [`tddy-github`](../../packages/tddy-github/) — `auth_service/vault.rs`
- [`tddy-daemon-auth`](../../packages/tddy-daemon-auth/) — tests only (the vault RPC harness lives here)
- [`tddy-workspace-web`](../../packages/tddy-workspace-web/) — `signin/CredentialVaultPrompt.tsx`, new `signin/thisMachineOrigin.ts`

## Summary

`UnlockVault` / `ResetVault` accept a plaintext vault passphrase over every transport, including LAN
HTTP and forwarded LiveKit calls. The operator's rule (2026-12-20): a plaintext secret is accepted
only from this machine — Desktop IPC or a loopback browser. This node makes "from this machine" a
stamped fact of every request and enforces it on the two vault RPCs.

## Scope

- [ ] `RequestMetadata` carries the HTTP peer address and the forwarding-header fact
- [ ] `caller_locality` / `require_this_machine` in `tddy-rpc`
- [ ] Router + web server stamp them for every HTTP call
- [ ] `UnlockVault` / `ResetVault` refuse non-local callers before any derivation or backoff count
- [ ] Dashboard vault prompt shows the refusal on a non-loopback origin

## Technical changes

### State A

`RequestTransport::Http` is stamped per call (`router.rs:179-183`) with no peer address; `axum::serve`
has no connect info (`web_server.rs:166-178`); `RequestMetadata` has `transport` + `sender_identity`
only. The one per-call transport gate is `first_login_admission::is_this_desktops_window`
(`InProcess` only). `unlock_the_vault` (auth_service/vault.rs:325-354) takes any caller.

### State B

Every HTTP request's metadata knows its peer and whether it was forwarded; `caller_locality` is the
single rule; both vault RPCs refuse `Elsewhere` with `permission_denied` before touching the throttle.

### Delta

| Package | Change |
|---|---|
| tddy-rpc | `message.rs`: `http_peer` + `over_http_from`; new `locality.rs` (+ unit tests) |
| tddy-connectrpc | `router.rs::handle_rpc` extracts `ConnectInfo` + forwarding headers |
| tddy-coder | `web_server.rs` connect-info make-service |
| tddy-github | `auth_service/vault.rs`: gate in unlock + reset |
| tddy-workspace-web | `CredentialVaultPrompt.tsx` + `isThisMachineOrigin` |

## Testing plan

Unit level for the rule (pure function over metadata); router level with an injected `ConnectInfo`
(no real LAN interface needed); one real loopback server test proving the web server stamps the peer;
handler level for the two RPCs with a real `SessionVaults` over a temp dir; one Cypress component spec
with an injected origin (Cypress itself runs on localhost).

## Acceptance tests

| Test | File | Validates |
|---|---|---|
| `a_loopback_http_caller_without_a_forwarding_header_is_on_this_machine` | `packages/tddy-rpc/src/locality.rs` (tests) | 127.0.0.0/8 and ::1 local |
| `an_http_call_whose_server_did_not_know_the_connection_is_elsewhere` | same | no peer → fail closed |
| `a_secret_from_elsewhere_is_refused_naming_it_and_where_to_type_it` | same | permission_denied text |
| `a_secret_from_this_machine_is_accepted` | same | Ok |
| `a_lan_http_caller_is_elsewhere` | same | 192.168.x / 10.x not local |
| `a_forwarded_loopback_request_is_elsewhere` | same | header makes it non-local |
| `desktop_ipc_unix_socket_and_direct_calls_are_on_this_machine` | same | InProcess, UnixSocket, Direct |
| `livekit_grpc_and_pipe_calls_are_elsewhere` | same | fail closed |
| `the_router_stamps_the_connection_peer_and_the_forwarding_header` | `packages/tddy-connectrpc/tests/router_stamps_caller_address.rs` | injected `ConnectInfo` → metadata |
| `the_web_server_hands_each_rpc_its_loopback_peer` | `packages/tddy-coder/tests/web_server_caller_locality.rs` | real loopback server |
| `unlock_vault_from_elsewhere_is_refused_and_counts_no_wrong_passphrase` | `packages/tddy-daemon-auth/tests/vault_passphrase_from_this_machine_acceptance.rs` | permission_denied, still locked, backoff untouched |
| `reset_vault_from_elsewhere_is_refused_and_sets_nothing_aside` | same | no `.locked-*` file |
| `unlock_vault_from_this_machine_opens_the_vault_as_before` | same | guard (passes before and after): loopback and Desktop IPC open |
| `a_lan_origin_shows_where_to_type_the_passphrase_instead_of_the_field` | `packages/tddy-workspace-web/cypress/component/CredentialVaultPromptThisMachineAcceptance.cy.tsx` | message, no input |
| `a_loopback_origin_shows_the_passphrase_field` | same | guard: unchanged |
| `is this machine at localhost, a .localhost name, 127.0.0.0/8 or [::1]` (+ 2) | `packages/tddy-workspace-web/src/signin/thisMachineOrigin.test.ts` | origin rule, incl. Tauri origins and look-alikes |

## TODO

- [x] Record initial discovery (`2026-12-20-vault-prompt-loopback-secrets-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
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

- **Per-call rule, not a loopback bind** (operator 2026-12-20): peers reach `/rpc` over the network for
  `MintLiveKitToken`; binding loopback would cut them off.
- **UnlockVault / ResetVault included** (operator 2026-12-20): one rule for every plaintext secret. A
  LAN dashboard can no longer type the vault passphrase.
- **Forwarding headers only subtract locality** (planner, approved in the PRD): a same-host reverse
  proxy would otherwise make every remote caller look local.
- **Fail closed** on `Grpc` and `Pipe`: no plaintext-secret RPC arrives over them today.

## Technical debt & production readiness

## Refactoring needed

## Validation results
