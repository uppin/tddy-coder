# 2026-12-12 — Terminals keep their state in memory; only the four most recent are rendered

Every attached session's terminals keep streaming, but at most **four** of them — across every
attached session and tab — hold a rendered view. A terminal's screen, scrollback, modes, scroll
position and history page live in an in-memory model outside the component tree, and rendering is a
granted **view slot**: when a fifth terminal is shown, the least recently shown one loses its view
(DOM and GPU renderer), keeps streaming into its model, and comes back whole the moment it is shown
again — its screen, its scrollback and the scroll position it was left at, without reopening its
stream. Closing a tab, detaching a session or a stream ending closes the stream and drops the
model, as before.

Browsers allow about 16 WebGL contexts, and every rendered pane had taken two (the live terminal
and the history page); about eight panes used to reach context loss and the degraded DOM renderer.
The cap holds the contexts in use at 2 × 4.

Part of the `#term-buffer` stack — the live terminal's bounded native scrollback
([2026-12-12, the live scrollback](2026-12-12-live-terminal-scrollback.md)) is what a restored
terminal comes back with, and this cap is what keeps eight panes from taking the GPU down.
