# 2026-12-13 — Restore the terminal viewport across reconnects and reloads

**Type:** Feature

The viewer's terminal viewport — foreground pane plus the distance in lines from that pane's
newest end — is persisted per `sessionId/terminalId` in `sessionStorage`
(`lib/terminalViewportPersistence.ts`; the `screenId.ts` precedent) and kept current on every
viewport move of the foreground pane and every pane swap. On the open of a fresh page or a
re-opened stream, the history double buffer restores it: following-the-tip lands live with no
fetch; a scrolled-up viewer gets the forward fill run for them and lands in the history page at
the remembered distance, its landing measured after the final fill chunk has parsed. A failed or
empty fill stays on live with the "Load earlier output" affordance — never a blank page — and the
persistence writes are held while a restore is pending so the remembered position survives the
failure for the next reload.

The model remembers the page viewport symmetrically with the live one (`rememberPageViewport`),
and a re-open's `rewire` forgets the live viewport: the snapshot repaint it carries invalidates
the lines it pointed at. The landing distance is a distance from the newest end, not an absolute
line — the snapshot repaint and ring eviction move absolute line numbers. Paged history fill
(only the bytes a restored viewport needs) stays future work; restore runs on today's full
forward fill.

Backlog entries narrowed, not closed: the daemon-side PageList item of
`2026-07-28-terminal-native-scrolling-model` and the unified-surface item of
`2026-07-28-terminal-lazy-scroll-up-livekit-transport-unified-surface` remain open.
