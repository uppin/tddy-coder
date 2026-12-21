# 2026-12-21 — Every prompt answers through the serving daemon's store

The inbox item answers any prompt — this daemon's or a peer's — through the serving daemon's
prompt store: plaintext over the local link, a peer's answer encrypted by that daemon under the
peer's pinned key. The dialog closes when the feed reports the prompt's resolution, and a
dismissal declines it at once.

Full scope (seven packages): [`2026-12-21-vault-prompt-peer-relay.md`](../../../dev/changesets/2026-12-21-vault-prompt-peer-relay.md).
Permanent docs: [session-notifications.md](../session-notifications.md).
