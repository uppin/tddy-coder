# tddy-terminal-web

The browser terminal: `TerminalView`, `TerminalSession`, the terminal chrome (status bar,
shortcut drawer, mobile keyboard, file drop and upload, enqueued-input overlay), the transport-agnostic
terminal feed and input delivery, and the terminal helpers (`lib/terminal*`, OSC 52, zoom). The live
pane keeps 10,000 lines of normal-screen scrollback with a "Jump to live" pill back to the bottom. A
terminal's state lives in the terminal model store (`src/model/`), and at most four terminals across
the page hold rendered views (`TerminalViewSlots`); the rest keep streaming into their models. Where
a viewer was reading is persisted per terminal in `sessionStorage` and restored across a reconnect
or a page reload.

It imports nothing from `tddy-web` and nothing from LiveKit; it reaches the outside world through
`tddy-client-web` (generated clients and ports), and renders with `tddy-ui-web`. The live terminal
simulator (`scripts/live-terminal-sim/`) is a dev/test tool beside `scripts/wheel-tui/`, not product
code.

Tests: `bun test src` and `bun run cypress:component` (specs mount with `cy.mountWithClients`).

Technical documentation: [docs/terminal-session.md](docs/terminal-session.md),
[docs/terminal-engine.md](docs/terminal-engine.md), [docs/xterm-engine.md](docs/xterm-engine.md).
