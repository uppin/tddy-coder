# 2026-12-06 — The terminal claim and the session resume retry instead of going quiet

A session view that could not take the terminal used to show "Controlled by another screen"
against an empty screen id and leave it there: the automatic claim made one attempt, swallowed
its failure, and never tried again; a claim the daemon never answered hung forever; a lease
feed that ended left the control state stale until a reload. Now the screen keeps claiming
(`steal:false`) on a capped exponential back-off (1 s doubling to 30 s) with jitter until the
lease is granted or a holder is named — saying on the toast why the last attempt failed (RPC
failure or timeout) while nobody holds the lease, instead of naming a phantom holder; every
claim RPC is bounded by a timeout; and the lease feed re-subscribes with the same back-off
when it ends.

The session **Resume** button spins and is disabled while a resume runs, and a failed resume
re-fires on the same back-off — showing the current error, a "retrying in Ns" countdown and a
Cancel — until it lands, the selection moves on, or the operator cancels it. The claim and the
resume share one back-off helper (`tddy-terminal-web`'s `retryBackoffMs`).

Feature: [session-drawer.md](../session-drawer.md) (Claim terminal CTA; Resume — spinner and
retry cycle), [terminal-sessions.md](../../daemon/terminal-sessions.md) (control lease).
