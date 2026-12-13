# 2026-07-28 — Terminal native scrolling model

**Category:** Future enhancement
**Source:** terminal-native-scrolling changeset, 2026-07-28

Adopts the native ghostty desktop scrolling model in the web (live `scrollback > 0`, native
`Scrollbar {total, offset, len}` on the page terminal, native scroll-to-bottom policy,
mouse-tracking gating). The live terminal now carries that native scrollback — 10,000
normal-screen lines (`LIVE_SCROLLBACK`, PR #1216), wheel-scrolled, with a jump-to-live pill —
though the PageList part below stays open. Future enhancements beyond that changeset:

- **Persisted scroll position across reconnects** — **the browser side is done** (2026-12-13,
  #1229): the viewport — foreground pane plus distance from the newest end — is persisted per
  terminal in `sessionStorage` and restored on a re-open or reload, landing a scrolled-up viewer
  in the filled history page. What remains of this item is only the **daemon-side PageList**
  remainder below, which would make the restore a server-side viewport instead of a client-side
  one.
- **Daemon-side PageList emulator** — the overlay double-buffer exists only because the browser
  emulator has no "insert at top of scrollback" API (a single terminal cannot lazily prepend older
  history). That held for ghostty-web and still holds for xterm.js, which the web terminal uses
  since `#xterm` 3/4 (PR #868): `write()` only appends there too. Without a prepend API, a
  daemon-side PageList emulator that holds the terminal state and renders the visible window over RPC would give a
  true single-terminal surface (no overlay, no second instance).
- **Paged forward-fill** — the page terminal is filled with the entire retained capture
  (`0 → anchor`), which transfers all bytes even though the terminal retains only the last
  `scrollback` lines. Page the forward-fill to fill the scrollback budget only (skipping bytes
  that would be discarded). (Already noted above; kept as the native-scrolling-scoped reference.)

## Not addressed by the terminal-service unification

The wire side is settled — one coordinate,
`terminal_session.TerminalSessionService`, one replay and offset implementation for every host and
for sandboxed sessions too
([terminal-session-service.md](../../../packages/tddy-terminal-rpc/docs/terminal-session-service.md)).
Every item above is a **browser** concern and none of them changed: the overlay double-buffer is
still two terminal instances, the page terminal is still filled from offset `0`, and there is
still no daemon-side PageList emulator. This entry stays open for the PageList remainder.
