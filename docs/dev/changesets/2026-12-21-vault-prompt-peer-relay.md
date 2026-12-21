# 2026-12-21 — Peers' prompts come to the operator's own daemon, which encrypts the answer

**Type:** Feature
**Streak:** `#vault-prompt` 4/5 (`peer-prompt-relay`, #1276, base `master` — n3 squash-merged
before the wrap, so the base collapsed to the trunk)

While an operator's store feed is open, the serving daemon follows `StreamHostPrompts` of every
eligible peer with that operator's token and merges what it hears into the feed under the peer's
id. A heartbeat frame every 10 s keeps a quiet forwarded feed alive past the peer forward's 30 s
idle timeout; an ended feed is followed again with backoff, and a peer's prompts that already
expired when its feed ends are resolved out. Each frame carries the prompt's resolution
(`HostPromptResolution`: answered, expired, cancelled, declined), so one operator never learns
another's prompt stopped being answerable. `reserved 8` retires the never-sent
`offered_auth_methods`.

An answer to a peer's prompt is encrypted by the serving daemon (RSA-OAEP, SHA-256, new
`answer_encryption.rs` lifted from the test twin into production) under the key the peer published
with that prompt, and forwarded as `AnswerHostPrompt` with `decline` honored; a decline carries no
answer bytes and stops the peer's waiting operation at once. Nothing about the answer is logged at
any level. A peer that departs between the follow and the forward is refused as an unknown prompt,
not panicked on ([W] fix `10434bfe8`).

Peer prompt keys are pinned by the serving daemon (`host_key_pins.rs`, persisted `0600` under the
tddy data dir through `tddy_fs::Fs` so unit tests hold a `MemFs`): pin on first sight from the key
bytes, `MATCHES`, `CHANGED` blocks answering until the operator confirms twice via
`ConfirmPeerHostKey` (local-only, operator-only), `MISMATCHED` refuses outright. A desktop's
sign-in credentials prompt is answered the same way, through the store.

The browser holds no keys at all: the five browser-crypto modules
(`encryptForHost`, `hostKeyFingerprint`, `hostKeyPinning`, `subtleCrypto`, `useHostPromptAnswer`)
are deleted with their tests, every dialog answers through `useOperatorPromptAnswer`, and
`noBrowserCrypto.test.ts` scans the three prompt-answering packages for any Web Crypto call. A
changed-key confirmation dialog (`operator-prompt-key-changed`,
`operator-prompt-confirm-key`) releases the key through `confirmPeerHostKey` in the store double.

- `tddy-service`: `host.proto` heartbeat + resolution frames, `reserved 8`,
  `AnswerHostPromptRequest.decline`; `operator_prompts.proto` fingerprint + standing,
  `HostKeyStanding`, `ConfirmPeerHostKey`.
- `tddy-host-service`: `host_prompt_stream.rs` (heartbeat, prime-then-follow dedup, resolution
  frames); `peer_prompt_follow.rs` (follows, keepalive, re-follow, reissue on release);
  `answer_encryption.rs`; `host_key_pins.rs`; `operator_prompt_store.rs` (peer answer/decline
  forwards, `confirm_peer_host_key`); `service/prompts.rs` (`decline` arm).
  `operator_prompt_store.rs` stands at 573 production lines (was 285); the follow/peer-answer
  code moves out post-stack — recorded in
  `packages/tddy-host-service/docs/code-issues/oversized-file-operator-prompt-store.md`, split
  deferred because n5 touches this file. `host_prompts.rs` untouched at 571 (record stands).
- `tddy-client-web`: `operatorPromptKey.ts` (`operatorPromptKeyOf`, the single place the wire
  field is read) and the store double (`hostKeyFingerprint`/`standing` on a raised prompt,
  `answerBytes`, `confirmPeerHostKey`).
- `tddy-hosts-web` / `tddy-web` / `tddy-session-web`: dialogs through the store, per-host feeds
  and fixtures removed.
- `tddy-rust-typescript-tests/gen`: regenerated (`protoc-gen-es` output, never split by hand).

Docs updated: [hosts-screen-add-key.md](../../ft/web/hosts-screen-add-key.md) (daemon encrypts,
daemon pins, local rule replaces the secure origin),
[projects-screen-multi-host.md](../../ft/web/projects-screen-multi-host.md) (trust model),
[screen-sharing-sessions.md](../../ft/web/screen-sharing-sessions.md) (desktop credentials),
[session-notifications.md](../../ft/daemon/session-notifications.md) (every prompt through the
store), [`insecure-origin-constraints.md`](../../../packages/tddy-web/docs/insecure-origin-constraints.md)
(State B: prompt answers hold no keys),
[`host-service.md`](../../../packages/tddy-host-service/docs/host-service.md) (heartbeat and
resolution frames, daemon encrypts),
[`host-add-key.md`](../../../packages/tddy-host-service/docs/host-add-key.md) (daemon-side
continuity), [`host-registry.md`](../../../packages/tddy-host-service/docs/host-registry.md)
(store-answered desktop credentials),
[`hosts-screen.md`](../../../packages/tddy-hosts-web/docs/hosts-screen.md) (daemon-side trust).

Backlog closed: `2026-10-21-desktop-sign-in-pins-the-advertised-fingerprint.md` (the daemon pins
the fingerprint it derives from the key bytes; the browser pins nothing) and
`2026-10-21-host-prompt-offered-auth-methods-is-never-sent.md` (field 8 removed with
`reserved 8` while `HostPromptEvent` changed). The stack's deferred-splits entry stays open; the
post-stack split now covers `operator_prompt_store.rs` alongside `host_prompts.rs`.

Final numbers at wrap: `cargo check -p tddy-host-service --tests`, `cargo check -p tddy-service`,
`cargo clippy -p tddy-host-service --tests -- -D warnings`, `cargo fmt --check` clean; zero
`TODO(peer-prompt-relay)`; Rust tests and Cypress run on CI post-ready (node constraints forbid
local `cargo test`; no Xvfb here).
