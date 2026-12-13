# 2026-12-13 — Page the history forward-fill to the scrollback budget

Loading a terminal's earlier output now transfers only what the history page can show. The page
terminal retains its last 50,000 lines (`PAGE_SCROLLBACK`); the fill asks the daemon for exactly
that window — the daemon answers where the last N retained lines begin
(`TerminalCapture::window_start_offset`, escape-boundary safe) and opens the fill there — so bytes
the page would discard are never transferred. Everything the viewer can scroll to is unchanged,
and a daemon or client without the window field answers byte-identically to before.

([Terminal Replay — Lazy Scroll-up History](../terminal-replay-lazy-scroll.md))
