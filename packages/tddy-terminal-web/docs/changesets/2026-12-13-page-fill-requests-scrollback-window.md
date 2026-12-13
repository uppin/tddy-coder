# 2026-12-13 — Page fill requests the scrollback window

**Type:** Feature

The history page's forward fill (`useHistoryDoubleBuffer`) constructs its
`TerminalHistoryForwardLoader` with `PAGE_SCROLLBACK` (50,000) lines, so every `GetTerminalHistory`
call it issues carries that window and the daemon opens the fill at the byte where the last
50,000 retained lines begin. The page lands at its bottom exactly as before; the older bytes the
page's scrollback would discard are never transferred.
