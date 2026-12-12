# 2026-12-12 — The view-cap story

**Type:** Feature

`src/tddy-terminal-web/TerminalViewCap.stories.tsx` — five simulated terminals (the live terminal
simulator, one per terminal) behind a show-button strip, one more than the view cap: only the four
most recently shown have a rendered view, an evicted terminal keeps streaming into its model, and
showing it again restores it with everything it printed in the meantime. Every terminal is owned
(`useOwnedTerminalModel`) and mounts `TerminalSession` inside `UploadProgressProvider`, as the
scroll-mode stories do.
