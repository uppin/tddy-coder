# 2026-11-29 — The terminal claim routes to the registry that arbitrates the input

**Type:** Fix
**Packages:** `tddy-terminal-web`, `tddy-session-web`, `tddy-web`, `tddy-session-lifecycle`

## Problem

Terminal input came back refused — `terminal controlled by another screen` — while the very screen
that sent it held (or had just been granted) the session's control lease.

`useTerminalControl` addressed two different lease registries. The auto-claim-on-attach and the
lease watch went to the owning daemon (`Session.client`), whose registry arbitrates the session's
terminal input and re-validates every input chunk (`CliSessionManager::claim_control` /
`verify_control`). The explicit "Claim terminal" steal-claim, though, was routed through the
session-scoped client (`buildSessionClient`) — the session's own participant — whose terminal
coordinate keeps **no** lease of its own: `CoderTerminalControl` grants unconditionally and
verifies every token as valid, the daemon's registry being, by that code's own account, "the one
that arbitrates, and this process is not it".

A claim answered by the session participant therefore put a token into `connected` that the
arbitrating registry never issued, and two symptoms followed from that split:

- On a session whose input the daemon serves — host-served sessions, and any runtime whose
  connection was replaced by a host-served one on re-attach (the hook's claim state is keyed on the
  session, token, client and screen id, never on the connection) — the daemon refused the screen's
  typing **while its own lease still named that very screen**, granted by the screen's own
  auto-claim and never displaced.
- On a session carried over its own room, the click "succeeded" against a registry that enforces
  nothing, while the daemon's watch — still subscribed with the previous token — kept reporting the
  screen as displaced, so the "Claim terminal" toast survived a click that had granted control.

## The fix

`tddy-terminal-web`: `useTerminalControl` claims through the one client it already watches with —
the owning daemon's. The `buildSessionClient` parameter is gone; there is no second registry to
split onto. The daemon's lease is the one the input is verified against, so a token in `connected`
is always one the arbitrating lease issued, on every route.

`tddy-session-web`: `SessionRuntime` stops building the claim's session-scoped client; the
session-scoped client remains what carries the session's terminal I/O.

`tddy-session-lifecycle`: acceptance tests pin the daemon-side semantics the fix relies on — a
screen that holds the lease types into the stream it opened before its claim resolved, a
same-screen re-claim leaves the held token valid, a displaced screen that steals control back is
served, and a stale chunk queued while displaced is refused while the keystroke after the re-claim
is served (`tests/terminal_input_while_holding_control.rs`).

`tddy-web`: `SessionParticipantRpcRouting` asserts both claims target the daemon participant — the
arbitrating registry — and none targets the session participant's.

Feature doc: [docs/ft/web/session-drawer.md § Terminal Control — "Claim terminal" CTA](../../ft/web/session-drawer.md#terminal-control--claim-terminal-cta).

## Known gap left open

On a room-carried session the **input** is served by the session's own process, which enforces no
lease at all — the daemon's lease arbitrates nothing on those routes. Pre-existing, recorded as
[docs/dev/todo/2026-11-29-terminal-input-on-a-room-carried-session-checks-no-lease.md](../todo/2026-11-29-terminal-input-on-a-room-carried-session-checks-no-lease.md);
the watch side is already honest about it (the coder's coordinate refuses `WatchTerminalControl`
precisely because its lease would lie).
