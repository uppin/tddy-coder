# PRD — The serving daemon keeps your prompts, and you answer them there

**Date**: 2026-12-20
**PRD Type**: Enhancement
**Streak**: `#vault-prompt` 2/5 (stack `loopback-secret-transport`, position 2)

## Affected features

- [hosts-screen-add-key.md](../hosts-screen-add-key.md) — the add-key dialog answers through the store
- [../daemon/clone-ssh-passphrase.md](../../daemon/clone-ssh-passphrase.md) — the start form's dialog
- [../daemon/session-notifications.md](../../daemon/session-notifications.md) — the inbox "Unlock key" item
- [session-package.md](../session-package.md), [create-session-package.md](../create-session-package.md)

## Summary

Today the browser sees even its own daemon's prompts over the LiveKit common room and must encrypt
every answer with Web Crypto, which a plain-http LAN origin does not have. The operator's design
(2026-12-20): a **session-bound prompt store on the daemon that serves the UI**. The UI reads the
signed-in operator's pending prompts from it, and sends the answer **in plaintext over the local
link only** — Tddy Desktop's IPC or a browser on this machine (node 1's rule). This node builds the
store for prompts the serving daemon raised itself, and moves the SSH key passphrase surfaces onto
it. Peers' prompts join it in node 4.

## Proposed changes

- A new operator prompt service on the serving daemon, reached over same-origin `/rpc` and Desktop IPC:
  - **a feed** of the caller's own pending prompts — every prompt raised for their GitHub user, primed
    with what is outstanding, then each new prompt **and each resolution** (answered, expired,
    cancelled, declined), so a dialog closes when its prompt stops being answerable;
  - **an answer** — plaintext, accepted only from a local caller and only from the operator's own
    credential (an agent's or a relay's token is refused as today), single use;
  - **a decline** — the operator dismisses the prompt; the waiting operation stops at once, as on
    cancel, instead of waiting out the expiry.
- The plaintext answer is handed straight to the operation waiting on it, never stored, never logged;
  the request prints redacted.
- The start form's passphrase dialog, the session inbox's "Unlock key" item and the Hosts screen's
  add-key dialog answer prompts of **this** daemon through the store. Prompts of other daemons keep
  today's path until node 4.
- A dashboard on a non-loopback origin sees the prompt, and in place of the field is told to answer
  from Tddy Desktop or a browser on this machine.

## Acceptance criteria

- [ ] The feed shows only the caller's own prompts, primed with the outstanding ones
- [ ] The feed reports a prompt's resolution (answered, expired, withdrawn, declined)
- [ ] A local plaintext answer reaches the waiting operation once; a second answer is refused
- [ ] A non-local answer is refused and leaves the prompt answerable
- [ ] An agent's token cannot read the feed or answer
- [ ] A decline ends the waiting operation at once and resolves the prompt cancelled
- [ ] The start form, the inbox item and add-key answer this daemon's prompts through the store, with no Web Crypto
- [ ] A dialog closes when its prompt resolves elsewhere
- [ ] A non-loopback dashboard shows the "answer from this machine" message instead of the field
