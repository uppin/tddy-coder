# 2026-12-21 — Peers' prompts answered through the store, encrypted by the serving daemon

**Type:** Feature

The store follows every eligible peer's `StreamHostPrompts` with the operator's token while the
operator's feed is open (`peer_prompt_follow.rs`: merge under the peer id, 10 s heartbeat against
the forward idle timeout, re-follow with backoff, expired prompts resolved out on feed end).
Answers are encrypted under the peer's published key (`answer_encryption.rs`: RSA-OAEP SHA-256)
and forwarded with `decline` honored; declines carry no answer bytes. Peer keys are pinned
per peer `daemon_instance_id` (`host_key_pins.rs`, `0600` through `tddy_fs::Fs`), first sight pins
from the key bytes, a changed key blocks until `ConfirmPeerHostKey` confirms twice, a mismatched
fingerprint refuses outright. A departed peer refuses as an unknown prompt ([W] fix `10434bfe8`).

`operator_prompt_store.rs` 285 → 573 production lines: recorded in
[`oversized-file-operator-prompt-store.md`](../code-issues/oversized-file-operator-prompt-store.md),
split deferred post-stack (n5 touches this file). `host_prompts.rs` untouched at 571.

Cross-package scope: [`2026-12-21-vault-prompt-peer-relay.md`](../../../../docs/dev/changesets/2026-12-21-vault-prompt-peer-relay.md).
