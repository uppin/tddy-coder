# 2026-12-12 — Session terminals are owned; at most four hold rendered views

**Type:** Architecture Change

Every pane that opened a terminal's stream now **owns** its terminal's state:
`GrpcSessionTerminal` and the room-carried Agent pane (`src/OwnedTerminalSession.tsx`) acquire the
terminal's model in `tddy-terminal-web`'s model store with the feed they opened
(`useOwnedTerminalModel(terminalModelKey(sessionId, terminalId), feed)`) and release it when they
unmount — which is what closes the stream, on a tab close, a session detach or a stream end,
whether or not the terminal had a view. `SessionRuntime` reports which terminal is on screen
(focused session, terminal tab active) as the terminal's `shown` prop.

Rendering follows the view cap instead of the mounts: at most four terminals across every attached
session and tab hold rendered views; an evicted terminal keeps streaming into its model, and
showing it again restores its view — screen, scrollback and scroll position — without opening a new
stream or asking for a snapshot.

The session-side in-memory `TerminalSessionService` backend
(`cypress/support/rpc/terminalSessionServiceBackend.ts`) records `closedTerminalStreams` — the
browser closing a bidi stream — so a spec can tell a closed terminal from one that is merely not on
screen. Acceptance: `SessionTerminalViewCap.cy.tsx` (4) and the tab-strip, feed-recovery,
input-ack and background-terminal suites unchanged; `TerminalInputAckAcceptance`'s overlay tests
clock only their reveal timer (`cy.clock(undefined, ["setTimeout", "clearTimeout"])`), which makes
the spec deterministic where a bare `cy.clock()` could crash on an xterm idle callback left pending
across a test boundary.
