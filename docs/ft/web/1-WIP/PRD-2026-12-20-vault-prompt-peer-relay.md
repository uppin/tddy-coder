# PRD — Peers' prompts come to your own daemon, which encrypts your answer for them

**Date**: 2026-12-20
**PRD Type**: Enhancement (security)
**Streak**: `#vault-prompt` 4/5 (stack `loopback-secret-transport`, position 4)

## Affected features

- [hosts-screen-add-key.md](../hosts-screen-add-key.md) — encryption and key continuity move from the
  browser to the serving daemon; the secure-origin requirement is replaced by node 1's local rule
- [projects-screen-multi-host.md](../projects-screen-multi-host.md) § trust model
- [screen-sharing-sessions.md](../screen-sharing-sessions.md) — a desktop's sign-in credentials prompt
- [../daemon/session-notifications.md](../../daemon/session-notifications.md) — a peer's inbox item

## Summary

After node 2, a prompt raised by **another** daemon — a peer such as `mantas-udoo-ros` cloning for a
split session, loading a key, opening its vault, signing in to a desktop — still reaches the browser
over the common room and is still encrypted in the browser, which needs a secure origin. This node
brings peers' prompts into the serving daemon's store too: the serving daemon follows its peers'
prompt feeds for the signed-in operator, and when the operator answers it encrypts the answer under
the **peer's** published key and forwards it. The browser stops doing cryptography.

## Proposed changes

- The store's feed includes every prompt any eligible peer raised for the operator, each naming the
  daemon it belongs to, and its resolution. A peer that goes quiet does not drop its prompts: the
  feed is kept alive, and a feed that ends is followed again.
- An answer to a peer's prompt is encrypted by the serving daemon (RSA-OAEP, SHA-256) under the key
  the peer published with that prompt and forwarded to the peer, which alone decrypts it. On the
  wire between daemons it is never plaintext.
- **Key continuity moves to the serving daemon.** A peer's key is pinned on first sight, computed from
  the key bytes, and kept across restarts. A **changed** key blocks answering that peer's prompts with
  an explicit warning; it is released only by the operator confirming, in two steps, that they checked
  the new key. A prompt whose advertised fingerprint disagrees with its key is refused outright.
- A decline is forwarded too, so a peer's waiting operation stops at once.
- A remote desktop's sign-in credentials prompt is answered the same way.
- The browser no longer encrypts, fingerprints or pins anything; the secure-origin requirement for
  answering is replaced by node 1's "from this machine" rule.

## Accepted trade-off (operator, 2026-12-20)

The plaintext of an answer to a **peer's** prompt now exists in three places: the operator's dialog,
the serving daemon (between the answer and its encryption, never logged or stored) and the peer that
raised it. Before, the serving daemon saw only ciphertext.

## Acceptance criteria

- [ ] A peer's prompt for the operator appears in the store's feed naming that peer; another operator's does not
- [ ] A peer's feed silent for longer than the forward idle timeout keeps its prompts; an ended feed is followed again
- [ ] An answer to a peer's prompt reaches the peer only encrypted under its published key, and unlocks there
- [ ] A changed peer key blocks answering until a two-step confirmation; a mismatched fingerprint is refused
- [ ] A decline reaches the peer and ends its operation at once
- [ ] A desktop's credentials prompt is answered through the store
- [ ] No Web Crypto call remains in the prompt flows; the browser pinning store is gone
