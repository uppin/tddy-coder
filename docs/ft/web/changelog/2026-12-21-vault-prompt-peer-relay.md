# 2026-12-21 — A peer's prompt is answered on your own daemon, encrypted for the peer

A prompt raised by another daemon now appears in your own daemon's prompt feed, naming that peer,
and your answer is encrypted by your daemon under the key that peer published — the browser holds
no keys, so answering works on an insecure origin and needs only the local rule. A peer's key is
pinned on first sight from the key bytes; a changed key blocks answering until you confirm the new
one twice, and a prompt whose fingerprint is not its key's own is refused outright.

Full scope (seven packages): [`2026-12-21-vault-prompt-peer-relay.md`](../../../dev/changesets/2026-12-21-vault-prompt-peer-relay.md).
Permanent docs: [hosts-screen-add-key.md](../hosts-screen-add-key.md) (daemon encrypts, daemon
pins, local rule),
[projects-screen-multi-host.md](../projects-screen-multi-host.md) (trust model),
[screen-sharing-sessions.md](../screen-sharing-sessions.md) (desktop credentials),
[session-notifications.md](../../daemon/session-notifications.md) (every prompt through the store),
and [`insecure-origin-constraints.md`](../../../packages/tddy-web/docs/insecure-origin-constraints.md).
