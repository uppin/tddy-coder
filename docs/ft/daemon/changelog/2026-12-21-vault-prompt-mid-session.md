# 2026-12-21 — A running session's vault reads ask for the passphrase

A vault that locks again after the start no longer fails the session's interactive reads: the
agent's `github-token` call, the work-item git tools, the work-queue tools and a resume first
settle the owner's vault, raising a vault passphrase prompt in that session's inbox — naming
the session and the operation — and waiting up to ten minutes. A session that started while
locked recovers once it opens. Background reads never ask.

Full scope (eight packages): [`2026-12-21-vault-prompt-mid-session.md`](../../../dev/changesets/2026-12-21-vault-prompt-mid-session.md).
Permanent docs: [session-auth.md](../session-auth.md),
[clone-ssh-passphrase.md](../clone-ssh-passphrase.md).
