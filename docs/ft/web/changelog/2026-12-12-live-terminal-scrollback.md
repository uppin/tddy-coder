# 2026-12-12 — Live terminal scrollback with a jump-to-live pill

The live terminal keeps 10,000 lines of normal-screen scrollback: the wheel scrolls output that has
already scrolled off while the session keeps producing, a scrolled-up viewport stays put, and a
"Jump to live ↓" pill returns to the bottom (typing does the same). The alternate screen keeps no
scrollback — full-screen, mouse-tracking TUIs own the wheel — and output older than the live buffer
stays on the greyed history page. Storybook adds the terminal's scroll-mode and full-screen-mode
stories on a live terminal simulator, covered by a Storybook e2e spec. (PRD:
[terminal-replay-lazy-scroll.md](../terminal-replay-lazy-scroll.md) § Decisions)
