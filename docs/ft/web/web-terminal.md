# Web Terminal

## Summary

A web application that displays an interactive terminal in the browser using the xterm.js terminal emulator. **tddy-demo TUI streaming over LiveKit** is implemented: TerminalView component in tddy-web receives ANSI bytes via TerminalService RPC, with Cypress E2E validation. A standalone generic terminal (user's default shell over WebSocket) remains available via the external Ghostty-web demo (`./serve_term.sh`), which is a separate tool and not part of the dashboard. In **daemon mode**, **ConnectionScreen** treats **`ListProjects`** as a row registry (**`ProjectEntry.daemon_instance_id`** identifies the owning daemon): one accordion and session table per row, with session assignment scoped to each session’s host.

## Recommended Setup

For a standalone shell outside the dashboard, use the external Ghostty-web demo (not a dashboard dependency):

```bash
./serve_term.sh
# or: bun x @ghostty-web/demo@next
```

Serves at http://localhost:8080 with WebSocket PTY at `/ws`. Works best on Linux and macOS.

## Background

tddy-coder currently operates as a CLI/TUI application. To enable remote observation and collaboration, a web-based terminal viewer is needed. A previously implemented Dioxus fullstack solution was archived; its architecture is documented in [docs/kb/dioxus-web-terminal.md](../../kb/dioxus-web-terminal.md).

## Architecture (Reference)

- **Terminal emulator**: xterm.js (`@xterm/xterm`), rendered with WebGL (`@xterm/addon-webgl`) where the browser offers a WebGL context and with xterm's DOM renderer otherwise; Unicode 11 character widths (`@xterm/addon-unicode11`), so emoji and CJK take two cells as the TUI laid them out. The terminal names its active renderer as `data-terminal-renderer` (`webgl` | `dom`); a WebGL context lost for good falls back to the DOM renderer
- **PTY**: Server-side PTY spawning the user's default `$SHELL`
- **Communication**: WebSocket between browser (xterm.js `Terminal`) and server (PTY process)

## Connected Terminal UX

When the terminal connects and renders, it supports:

- **Fullscreen**: Fills 100% of the viewport (width and height). **Connection chrome** overlays sit above the terminal (high `z-index`, pointer events on controls only).
- **Auto-focus**: Keyboard focus is set on the terminal when ready. User can type immediately. (On mobile, auto-focus is disabled; see Mobile UX.)
- **Live scrollback**: the live terminal keeps **10,000 lines** of normal-screen scrollback, so the wheel scrolls output that has already scrolled off while the session keeps producing. A viewport scrolled up **stays put** while output arrives, and a **"Jump to live ↓"** pill at the pane's bottom-right returns to the bottom — typing does the same. The **alternate screen keeps none** (a full-screen, mouse-tracking TUI owns the wheel). Output older than the live buffer stays on the greyed history page ("Load earlier output" / "View history"); see [Terminal replay — lazy scroll](terminal-replay-lazy-scroll.md).
- **Adaptive size**: FitAddon auto-sizes the terminal to its container. Resize events are sent to the virtual TUI via `\x1b]resize;{cols};{rows}\x07`.
- **Font zoom (pitch)**: The terminal supports **pitch-in** (larger glyphs), **pitch-out** (smaller glyphs), and **reset** to the session baseline. There are **no on-screen +/−/0 buttons**; zoom is via **keyboard** (**Ctrl** or **⌘** with **+**/**=**, **-**, or **0** when focus is inside **`[data-testid='terminal']`**), **two-finger touch pinch**, **trackpad pinch** (**`wheel`** with **`ctrlKey`**), or programmatic **`CustomEvent`** dispatch. Default font bounds are **8–32** px with step **1**; at the minimum or maximum, further pitch-in or pitch-out is ignored. **`TerminalView`** exposes the live size on **`data-terminal-font-size`** (integer string). Font changes apply to the running xterm.js **`Terminal`** (`options.fontSize`), then **`FitAddon.fit()`** recomputes columns and rows; **`onResize`** runs when the grid changes, so the existing resize OSC sequence reaches the TUI backend on the same input path as keyboard data. **`TerminalSession`** accepts **`fontSize`** (default **14**) and passes it to **`TerminalView`** as the reset baseline. Bridge events use **`tddy-terminal-zoom`** and **`tddy-terminal-font-size-sync`**; payloads are validated before handling. Optional trace logging uses **`VITE_TERMINAL_ZOOM_DEBUG=true`** in the Vite build, or **`debugLogging`** on **`TerminalView`**. Implementation reference: [terminal-zoom.md](../../../packages/tddy-terminal-web/docs/terminal-zoom.md).
- **Touch/mouse mode**: When `--mouse` is set on tddy-coder, the TUI sends EnableMouseCapture. xterm.js encodes the mouse as SGR sequences `\x1b[<Pb;Px;PyM/m` (press/release, button 64/65 for the wheel) and the terminal forwards them via onData — exactly one report per click and per wheel step. Click-to-select and scroll work. A tap on mobile reaches the TUI as a click (see Touch forwarding). The TUI draws Enter and (when wide enough) Stop affordances to the right of the prompt; see [Mouse mode: Enter control](../coder/tui-status-bar.md#mouse-mode-enter-control) and [Mouse mode: Stop control](../coder/tui-status-bar.md#mouse-mode-stop-control). **Mouse works in every session, not just the newest one**: a terminal only reports mouse events after it has itself seen the TUI's mouse-tracking DECSET — emitted once at startup and eventually trimmed out of the server's replay buffer — so the server restores the input modes still in effect on every attach: the screen snapshot every host terminal opens with carries them (mouse tracking and encoding, bracketed paste, focus reporting, application keypad, cursor style), and the legacy replay re-issues the mouse modes as its first frame. Opening an older session, reconnecting, or reloading the page all restore click, drag and scroll.
- **Selection inside a mouse-tracking program**: in a terminal whose program tracks the mouse — a tddy-created tmux session (`mouse on`, so tmux forwards the wheel to the program or scrolls its own history in copy-mode), a TUI with mouse mode — a plain drag belongs to the program. The browser's own selection is forced with **Shift-drag**, and on macOS additionally **Option-drag** (`macOptionClickForcesSelection`, set on the engine's `Terminal` options). A tmux copy-mode copy reaches the viewer's clipboard through the OSC 52 forwarding (below).
- **Reconnect shows the current screen**: every host terminal stream — first connect, reconnect after a transport blip, remount — opens bidi `StreamSessionTerminalIO` (over RPC over LiveKit or RPC over Tauri IPC) with `mode = SNAPSHOT`. The host answers with one repaint of the terminal's visible state, including a full-screen TUI on the alternate screen, followed only by later output with contiguous offsets, so the terminal shows the right picture immediately — no browser resize, no SIGWINCH, no wait for the application to repaint. Keystrokes travel up the same stream with cumulative input offsets. Daemon side: [Terminal sessions § Snapshot on (re)connect](../daemon/terminal-sessions.md#snapshot-on-reconnect).
- **A terminal that drifts repairs itself**: the browser checks that every frame starts where the previous one ended. A frame that does not — bytes lost or repeated on the way — is not painted; the terminal asks the host for a fresh snapshot on the same open stream (no reconnect) and keeps showing the last consistent screen until it arrives. The host also sends one unasked when the terminal falls behind its live output. Daemon side: [Terminal sessions § Resync at any point](../daemon/terminal-sessions.md#resync-at-any-point).
- **Watching never needs control**: a screen that does not hold the terminal's control lease — a second tab, or one whose control another screen took — still opens the terminal and sees it live; the lease only bars typing into it (and resizing it).
- **Input not delivered**: a keystroke sent while another screen holds the terminal's control lease is dropped by the host and answered on the stream with a refusal; the pane shows **"Input not delivered: terminal controlled by another screen"** until a later keystroke is acknowledged. The stream stays open, so claiming control again resumes typing.
- **Room-carried sessions open with a snapshot too**: a session carried over its own LiveKit room (`terminal.TerminalService/StreamTerminalIO`) asks for a snapshot in the first message of every open, so a reconnect shows the current screen at once rather than a replay of raw output and a forced redraw. Its frames carry offsets; a frame that does not continue the screen is dropped and a fresh snapshot is asked for on the same stream. Daemon side: [Terminal sessions § Room-carried terminals](../daemon/terminal-sessions.md#room-carried-terminals-terminalterminalservicestreamterminalio).

### Enqueued-input overlay (slow networks)

Terminal input is accountable end-to-end: each chunk the browser sends carries a cumulative byte
**`input_offset`**, and the daemon (or tddy-coder participant) **acks the applied offset** back on the
terminal's output stream via the `SessionTerminalOutput.acked_input_offset` field. If input
stays un-acknowledged for **500 ms**, the terminal shows a single-line **enqueued-input overlay** of
exactly what was typed-but-not-yet-confirmed; as ACKs arrive it collapses from the front (typing
`HELLO WORLD`, an ACK of `HEL` leaves `LO WORLD`), and it hides once everything is acked. Keyboard
text renders inline; a run of mouse events collapses to one `🖱` glyph with a count; content past the
line collapses to a trailing overflow glyph. On a fast link the ACKs beat the threshold and the
overlay never appears. Full spec: [enqueued-input-overlay.md](enqueued-input-overlay.md).

### File drop upload

Dragging one or more files from the host OS onto the terminal viewport uploads them to the
session's host machine and then behaves exactly as if the files had been dragged onto the
on-host terminal — the uploaded files' **absolute host paths are typed into the terminal
input**. The drop surface and the mobile Attach affordance belong to the one session terminal
(`TerminalSession`), so every session has them whichever way its bytes travel.

**Drop → upload → type-path flow:**

1. **Drag over** the terminal shows a drop overlay
   (`data-testid="terminal-drop-overlay"`, label "Drop files to upload") over the
   `[data-testid='terminal']` region. The overlay clears on drop or drag-leave.
2. **On drop**, the web generates one **drop id** (a UUID) for the whole gesture and, for
   each dropped file, streams the file to the host in ordered chunks over the
   `session_files.SessionFilesService.UploadSessionFileChunk` unary RPC (see
   [§ Upload RPC](#upload-rpc-drag-to-upload)). Files land at
   `{session_dir}/uploads/{drop_id}/{filename}` on the host, where `session_dir` is the
   session's unified session directory (`~/.tddy/sessions/<session-id>/`). A fresh
   per-drop subfolder preserves original filenames and makes collisions impossible.
3. **On completion**, the successfully uploaded files' absolute host paths are inserted into
   the terminal input, **space-separated**, each **shell-escaped** (single-quote wrapped,
   embedded quotes escaped), followed by a **single trailing space** and **no newline** — the
   cursor rests after the path(s) so the user can keep typing or press Enter themselves. This
   matches how a native terminal (including on-host Ghostty on macOS) inserts a dragged path.
   Insertion reuses the ordinary terminal input path (`sendInput` for gRPC,
   `enqueueTerminalInput` for LiveKit), so no new transport is involved for the "typing".
4. **Multiple files** in one drop share the drop id, upload **one after another** (each file's
   chunks are sent in order, one round trip at a time), and are inserted as one space-separated
   run in **drop order**, regardless of completion order (`'a.pdf' 'b.png' 'c.csv' `).
5. **No client-side size cap** — files of any size stream in chunks.
6. **Failures are surfaced, not fatal**: if a file's upload fails mid-stream (network / daemon
   error), that file is **skipped** — its path is **not** inserted — an error is shown in the
   bottom strip (see below), and the remaining files still upload and insert.
7. **A stalled chunk fails the file** — every chunk RPC carries a deadline
   (`UPLOAD_CHUNK_TIMEOUT_MS`), so a request the daemon never answers surfaces as a failed file
   (rule 6) instead of leaving the drop pending forever with no path typed and no error.
8. **The drop id must not need a secure context.** tddy-web is normally reached over plain
   `http://` on a LAN address, where `crypto.randomUUID` does not exist; the drop id comes from
   `lib/randomId.ts`'s `randomUuid()` so the gesture works on any origin. See
   [insecure-origin-constraints.md](../../../packages/tddy-web/docs/insecure-origin-constraints.md).

**Chunk size, delivery, and how long a drop takes.** Each chunk's whole RPC is sized to fit **one**
LiveKit data packet (48 KiB of file bytes; see
[terminal-file-upload.md](../../../packages/tddy-terminal-web/docs/terminal-file-upload.md)), because a
request large enough to be split into chunk frames is lost outright if any one frame is dropped.
Chunks are strictly serial, so a drop is round-trip bound, not bandwidth bound: a measured 2 MB drop
over the LiveKit data channel took ~40 s (~47 KB/s). The only feedback during that time is the
aggregate bar in the Host Stats Footer, which is far from the terminal the user is watching — so a
large drop can read as "nothing happened" until the path appears. Known limitation; a
write-at-`offset` upload RPC (allowing several chunks in flight) and progress feedback on the
terminal itself are the tracked follow-ups.

**Upload progress (bottom strip):** progress renders in the screen-level **Host Stats Footer**
(`data-testid="host-stats-footer"`) as a single **aggregate determinate bar**
(`data-testid="upload-progress-indicator"`) labeled `"{n} files · {pct}%"`, where the percent
is total bytes uploaded across all files in the drop. The indicator **appears when a drop
starts** and **auto-hides** shortly after the drop completes; a failed file briefly shows an
error (`data-testid="upload-progress-error"`, e.g. "⚠ upload of report.iso failed — skipped").
See [host-stats-footer.md § Upload progress](./host-stats-footer.md#upload-progress-drag-to-upload).

<a id="file-drop-in-tddy-desktop"></a>
**In Tddy Desktop.** The desktop window keeps Tauri's native drag-drop handler, because it is the
only thing that knows a dropped file's **real path** — and while it is on, the webview never sees an
HTML5 `dragover` or `drop` for a drag from the OS. The window relays each drag step to the page
(`tddy://native-file-drop`, positions in CSS pixels) and the page hit-tests it against its
terminals:

1. **Drag over** a session terminal shows the same `terminal-drop-overlay` on the terminal under the
   pointer only; it clears when the drag leaves, drops, or moves off the terminal. A drag that
   carries no paths (one started inside the page) highlights nothing.
2. **Drop on a session whose agent reads this machine's files** — an unconfined session on the
   daemon the application hosts (`SessionEntry.reads_host_paths` and `daemon_instance_id` is the
   application's own) — types the **real paths**: same quoting, separator and trailing space as
   above, no upload. The overlay reads "Drop to insert the file paths".
3. **Drop on any other session** — another host; or on this machine but jailed (`sandbox`),
   managed-codebase, split from its checkout (including sandboxed-codebase), or running its tools
   over SSH — **uploads** the files exactly as a browser drop does, reading their bytes off this
   machine through the window, and types the uploaded paths.
4. **A folder cannot be uploaded**: it is **refused** with a visible message on the terminal
   (`data-testid="terminal-drop-refused"`, naming the folder); the files dropped beside it still
   upload. A file the window cannot read is refused the same way.
5. **Delivered as a paste**: dropped paths reach the PTY through the terminal's paste, so a program
   that enabled bracketed paste (DEC 2004 — Claude Code does) receives them between `ESC [ 200 ~`
   and `ESC [ 201 ~`. That is how Claude Code recognises a dropped image path and attaches the
   image. Applies to browser drops too.
6. **Only what was dropped is readable**: the window serves the bytes of the most recent drop's paths
   and refuses every other path.

A drop that lands outside every terminal does nothing.

<a id="upload-rpc-drag-to-upload"></a>
**Upload RPC.** A unary method on `session_files.SessionFilesService` (the web drives chunking, so
upload **progress is known client-side** and the same call works over both grpc-web and the LiveKit
data-channel — no client-streaming RPC is required):

- `rpc UploadSessionFileChunk(UploadSessionFileChunkRequest) returns (UploadSessionFileChunkResponse)`
- `UploadSessionFileChunkRequest { string session_token; string session_id; string upload_id; string file_name; bytes data; bool last; }` —
  `file_name` is a **basename only** (path separators / `.` / `..` / empty are rejected);
  chunks for a given `(upload_id, file_name)` arrive **in order** and are **appended**.
- `UploadSessionFileChunkResponse { string host_path; }` — the file's **absolute host path**,
  populated only on the final chunk (`last = true`); empty on non-final chunks.
- Like every `SessionFilesService` method, an invalid `session_token` is rejected with an
  **unauthenticated** error. The daemon writes only under
  `{session_dir}/uploads/{upload_id}/` with a canonicalize-and-contain guard, so a crafted
  `file_name` can never escape the uploads directory.

### Connection chrome

When **`TerminalSession`** is mounted with **`connectionOverlay`**, connection controls render in a dedicated top row (**`TerminalConnectionStatusBar`**, `data-testid="terminal-connection-status-bar"`) above the terminal area. The row uses **`role="toolbar"`** and **`aria-label="Terminal connection"`**. **`ConnectionTerminalChrome`** supplies the interactive content; supported layouts are **`corner`** (controls over the terminal canvas), **`paneHeader`** (compact dot + menu for floating toolbars), and **`statusBar`** (horizontal toolbar: build id, status dot, fullscreen; no overlay on the grid). **`TerminalSession`**, **`ConnectionScreen`**, and the standalone connected view use **`chromeLayout="statusBar"`** inside the status bar wrapper.

**Placement modes** (**`connectionChromePlacement`** on **`TerminalSession`**, default **`floating`**):

- **`floating`**: Full status bar — build id, status dot, fullscreen control, and an optional trailing slot for the mobile keyboard affordance when **`showMobileKeyboard`** applies.
- **`none`**: Compact status bar — status dot and menu (and optional mobile keyboard slot); build id and fullscreen controls are omitted so overlay / mini terminal presentations stay unobstructed.

The shell includes:

- **Build ID**: Shown in the status bar row when provided (`data-testid="build-id"`) whenever the placement mode includes it.
- **Status dot**: **`data-testid="connection-status-dot"`**. Attribute **`data-connection-status`** reads **`connecting`**, **`connected`**, or **`error`** for the LiveKit / token phase. While **`connecting`**, the dot uses a pulse animation; steady colors distinguish **`connected`** and **`error`**. Users who prefer reduced motion receive a non-animated connecting state via **`prefers-reduced-motion`**.
- **LiveKit status strip**: With the overlay enabled, the plain **`livekit-status`** row does not occupy layout during **`connecting`** or **`connected`**; the dot carries those phases. Token, room, and stream failures surface through **`data-testid="livekit-error"`** and related error UI.
- **Fullscreen**: A dedicated control (`data-testid="terminal-fullscreen-button"`, in the status bar row when placement is **`floating`**) enters or exits document fullscreen on the connected terminal subtree. The implementation uses the standard Fullscreen API with vendor-prefixed fallbacks (`packages/tddy-terminal-web/src/lib/browserFullscreen.ts`). The parent passes **`fullscreenTargetRef`** to select the element; when absent, chrome supplies an internal fullscreen target wrapper (`data-testid="connection-chrome-fullscreen-fallback-target"`). **`fullscreenchange`** and **`webkitfullscreenchange`** on **`document`** keep the control label in sync with the active element.
- **Menu**: Activating the dot opens a menu with **Disconnect** (`data-testid="connection-menu-disconnect"`) and **Terminate** (`data-testid="connection-menu-terminate"`) when the host passes **`onTerminate`** (daemon flows with session context). The standalone GitHub connect flow omits **Terminate** when no session-backed handler exists. **Terminate** runs a native **`window.confirm`** dialog; **`onTerminate`** runs only after the user confirms. The menu closes on **Escape** or an outside pointer press.
- **Interrupt (Stop)**: There is no web **Stop** button; interrupt is the TUI **Stop** pane (red **U+25A0**), to the right of the Enter strip. Clicks are SGR mouse bytes to the virtual TUI, same path as keyboard **Ctrl+C** (byte **0x03**).

**Layout acceptance (tests)**: Pure geometry helpers in **`terminalStatusBarLayout.ts`** express rules such as “status bar bottom meets or above terminal top” and “control centers lie outside the terminal grid.” Bun tests cover **`terminalStatusBarLayout`**; Cypress **`TerminalSessionChrome.cy.tsx`** imports the same helpers so assertions stay aligned with the library.

**ConnectedTerminal** wrappers (**App** after connect and **ConnectionScreen** after session connect) render the fullscreen **`connected-terminal-container`** with this chrome during JWT acquisition so the status dot reflects the loading phase while **`livekit-status`** text stays suppressed for normal overlay states. On the daemon **ConnectionScreen**, each attached session can mount under a per-session root with **`data-testid="connection-attached-terminal-{sessionId}"`** (URL-encoded segment in the attribute matches the session id string).

Implementation reference: [terminal-connection-chrome.md](../../../packages/tddy-terminal-web/docs/terminal-connection-chrome.md).

### Clipboard writes from the terminal (OSC 52)

A program in any session terminal (agent, bash, harness or tmux tab) can put text on the viewer's clipboard by printing an OSC 52 write, `ESC ] 52 ; <selection> ; <base64> BEL` (or `ESC \` as the terminator). tmux copy-mode, Neovim over OSC 52 and the Claude CLI's copy all use it. The terminal decodes the payload and writes the text to the clipboard of the machine the viewer is on, so it can be pasted outside the session. The bytes still reach the emulator unchanged, so the output around a sequence renders as before, and a sequence split across output chunks is recognized once. A write inside the content a terminal opens with (its initial content) copies once, not once per render.

Only writes are honoured. A read (`?` payload) is ignored and never answered, so a program cannot read the viewer's clipboard. A selection other than the default or `c`, an empty payload, invalid base64, bytes that are not UTF-8, and a payload that decodes to more than 1 MiB are dropped without touching the clipboard. Implementation reference: [terminal-osc52-clipboard.md](../../../packages/tddy-terminal-web/docs/terminal-osc52-clipboard.md).

### Mobile UX

On touch-capable devices or narrow viewports (width &lt; 768px):

- **Keyboard-aware resize**: The terminal container uses the Visual Viewport API. When the virtual keyboard opens, the container shrinks to fit the visible area above the keyboard; when it closes, the terminal fills the screen again.
- **Manual keyboard button**: A floating "Keyboard" button appears at the bottom center. Tapping it focuses the terminal (opens the virtual keyboard). The button hides while the keyboard is open and reappears when it closes.
- **File upload from the Keyboard strip**: Mobile has no OS drag-and-drop, so the upload/drop gesture is initiated from the **Keyboard strip** (the bottom bar hosting the Keyboard button). An **Attach** button (`data-testid="terminal-upload-button"`) sits beside the Keyboard button and opens the native multi-file picker (`<input type="file" multiple>`). Picked files run the **identical** upload → type-path flow as a desktop drop (same `UploadSessionFileChunk` streaming, same `{session_dir}/uploads/{drop_id}/` destination, same escaped-path insertion, same bottom-strip progress). The Attach button belongs to the session terminal's mobile-affordance slot, so it is present in every session: `showMobileKeyboard` defaults to the mobile viewport check and a host can force it either way.
- **Focus prevention**: Tapping the terminal does not open the keyboard. The terminal uses `preventFocusOnTap` (event prevention + readonly textarea) so the keyboard opens only when the user taps the Keyboard button.
- **Touch forwarding**: Tap-to-click works for TUI menus and interactive elements. A tap is re-synthesised as the `mousedown`/`mouseup`/`click` the browser withholds once focus prevention cancels `touchstart`, at the touch point, and xterm.js reports it to a mouse-tracking TUI (vim, htop, the Claude CLI) as one SGR press and release. Only a tap is reported: a drag or a **second finger** on the surface (pinch) sends no press, so a swipe that starts on a clickable TUI affordance does not press it. **Two-finger pinch** on the terminal adjusts **font size** (same bounds and steps as pitch in/out); disable with **`pinchZoomFont={false}`** on **`TerminalView`** if needed.
- **Touch scrolling**: A **one-finger vertical drag** scrolls; dragging **down** pulls earlier output into view. Who owns the gesture is decided at `touchstart`, the same three ways the wheel is on desktop, and each line of finger travel is one notch: a TUI that **tracks the mouse** (the Claude CLI does) is sent an **SGR wheel report** (button 64 up / 65 down) at the touch point; the **alternate screen** (DEC 1049) without mouse tracking — a pager such as `less` — is sent the **arrow key** xterm.js sends for a wheel step there; in the **normal screen** the drag scrolls the emulator's own scrollback. In both TUI routes the application scrolls its own content and the lazy-history double buffer is never engaged. See [Terminal replay — lazy scroll](terminal-replay-lazy-scroll.md).
- **Build ID**: The build id is shown in the top-left when connected for cache verification on mobile: a hash of the sources in a bundle Bazel builds, the time of the build in one `bun run build` makes, and `development` on the dev server.
- **Mobile shortcut drawer**: A floating, draggable panel (`data-testid="shortcut-drawer"`) renders shortcut preset buttons when `showMobileKeyboard` is `true` and the session has a non-empty `mobileShortcuts` list. Each button sends the correct ANSI/VT escape sequence to the terminal via the same `pushInput` path as keyboard input. The panel snaps to the nearest screen edge on drag release (`data-snap-edge` = `top | bottom | left | right`). Shortcut presets are resolved per-tool at session attach time (`resolveShortcutsForSession` in `src/lib/toolShortcuts.ts`): **tddy-coder** sessions get Shift+Tab, Ctrl+C, Escape; **claude-cli** sessions get Escape, Ctrl+R, Ctrl+C; other tools get no drawer.

## Daemon mode: Connection screen (project-centric)

When `tddy-daemon` serves the web bundle (`daemon_mode: true`), authenticated users see **ConnectionScreen** (not the manual LiveKit URL form):

### URL routes (daemon mode)

- **Session list**: `/` — project tables, **Other sessions**, create project, presence panel when configured.
- **Terminal**: `/terminal/{sessionId}` — one URL-encoded path segment after the fixed prefix `/terminal`. **`terminalPathForSessionId`** and **`terminalDeepLinkSessionPath`** build the same encoded path for navigation and deep links.

**Concurrent terminal attachments**

- The client keeps a **map** of **`sessionId` → LiveKit connection parameters** for every active attachment. There is **no** fixed cap on how many sessions attach at once; practical limits follow browser memory and WebRTC resources.
- **Start New Session**, **Connect**, and successful deep-link **connectSession** / **resumeSession** calls **merge** a new entry or **replace** the params for an existing **`sessionId`** in that map. A second **Connect** on a different session **does not** remove the first; each session keeps its own LiveKit room name, identities, and debug flag.
- **Focused session**: The path `/terminal/{sessionId}` selects the focused attachment when that id is present in the map. With multiple attachments, the address bar path determines which session owns **fullscreen** presentation; **overlay** / **mini** render **one** floating **`ConnectedTerminal`** per attached session (stacked under **`terminal-reconnect-overlay-root`**), each wrapped for automation with **`data-testid="connection-attached-terminal-{sessionId}"`**.
- **Disconnect** on one session removes **only** that map entry and reconciles the URL to a remaining attachment when needed. **popstate** navigation to the session list (`/`) clears **all** attachments and sets presentation to **`hidden`**.
- **`ListSessions`** polling: when a row for an attached session becomes inactive, the client drops **that** attachment from the map; other sessions stay attached.

**Attach behavior and presentation**

- **`nextPresentationFromAttach`** classifies **new** attach (**Start**, **Connect**, successful deep-link **connectSession**) vs **reconnect** attach (**Resume**, successful deep-link **resumeSession**). Both kinds select **`overlay`** presentation from the helper without an automatic history **push**; the screen applies a **`replace`** navigation to `/terminal/{sessionId}` after a successful attach so the address bar matches the focused session. The session list remains visible behind floating terminals unless the user expands to **fullscreen**.
- **Expand** on a floating preview **pushes** the terminal route and switches to **`full`** presentation. **Back** on the dedicated fullscreen terminal switches to **`mini`** presentation without tearing down LiveKit for that session and without issuing another **connectSession** / **resumeSession**.

**Deep link** (`/terminal/{id}` on full page load): **`ConnectionScreen`** attaches with **`connectSession`**, then **`resumeSession`** if connect fails. If the session is **already** in the attachment map, the deep-link effect does not issue another RPC.

- **Disconnect** (from the dot menu on a given terminal) removes that session from the map and updates history when other attachments remain. **popstate** to `/` clears **all** attachments and resets presentation to **`hidden`**. A full page load on `/terminal/{id}` loads the SPA (same **`index.html`** as `/`; the static server uses SPA fallback for unknown paths). If the id is not in **`ListSessions`**, a **session not found** banner appears with **Back to sessions** (returns to `/`).
- **OAuth**: `/auth/callback` is unchanged; **`App`** renders **`AuthCallback`** for that path.

Implementation reference: **`terminalPresentation`** helpers ([terminal-presentation.md](../../../packages/tddy-terminal-web/docs/terminal-presentation.md)), **`ConnectionScreen`**, **`appRoutes.ts`**.

**Standalone** (`daemon_mode: false`): connection uses **query parameters** (`url`, `identity`, `roomName`, optional `debug`). A **`/terminal/...`** path is not part of the standalone flow; the client **replaces** the URL with **`/`** on load if such a path is present so the address bar matches the documented standalone model.

Implementation helpers: **`packages/tddy-web/src/routing/appRoutes.ts`**. Static serving: **`packages/tddy-coder/src/web_server.rs`** (`ServeDir` fallback to **`index.html`**).

- **Create project** (collapsible): name + git URL → `CreateProject` (clone or adopt existing path under `~/repos/<name>/` by default). Optional **path under home** overrides the clone destination (e.g. `Code/my-app`).
- **Projects** as collapsible sections (`<details>`): each row comes from **`ListProjects`** and represents one registry entry, including **`daemon_instance_id`** (the owning daemon for that row). The session list screen renders **one accordion per row**: when **`daemon_instance_id`** is non-empty, automation keys use **`projectId__daemonInstanceId`** (for example **`data-testid="project-accordion-{projectId}__{daemonInstanceId}"`** and **`data-testid="sessions-table-{projectId}__{daemonInstanceId}"`**); when it is empty (legacy single-daemon payloads), keys use **`projectId`** alone. The same logical **`project_id`** on two daemons therefore appears as **two** accordions, each with its own session table and **Start New Session** form state. Each section shows name, git URL, **`main_repo_path`**, a visible host label derived from the row’s **`daemon_instance_id`**, then **Host** (target daemon instance from **`ListEligibleDaemons`** for the next **`StartSession`**), **Tool** (options from **`ListTools`**, reflecting daemon **`allowed_tools`**), **Backend** (options from **`ListAgents`**, reflecting daemon **`allowed_agents`**; each option’s value is the agent **`id`** sent on **`StartSession.agent`**; the selected backend is the first list entry unless a prior choice for that composite row still appears in the list), **Workflow recipe** (control defaults to **`free-prompting`**; **`StartSession.recipe`** accepts **`tdd`**, **`tdd-small`**, **`bugfix`**, **`free-prompting`**, or **`grill-me`**, aligned with **`recipe_resolve`**), and **Debug logging** (browser terminal only)—all **per session**, not stored on the project—then **Start New Session** (**`StartSession`** with **`project_id`**, optional **`daemon_instance_id`**, and **`recipe`**), and a table of sessions that belong to **that** project row (**matching `project_id` and session `daemon_instance_id`**). Session tables include a **Host** column (**`daemon_instance_id`** from **`ListSessions`**). Connect/Resume in that section uses that row’s debug setting.
- After authentication, the client loads **Tool** and **Backend** options together (`ListTools` and `ListAgents`); a failure in either RPC clears both lists and surfaces an error in the shared connection error area.
- **Other sessions**: Connect/Resume uses a separate **debug** checkbox for that list (sessions not tied to a listed project).
- Sessions whose **`project_id`** is not registered on **that session’s host** (among listed project rows) appear under **Other sessions**. Scoped rows match **`project_id`** on a project whose **`daemon_instance_id`** equals the session’s **`daemon_instance_id`**.
- **Project association for unscoped sessions**: When **`project_id`** is empty, resolution runs only against **project rows whose `daemon_instance_id` matches the session’s `daemon_instance_id`**. Among those, the UI assigns a session to a project if **`repoPath`** equals that project’s **`mainRepoPath`** or is a subdirectory of it (git worktrees under the main clone). If several projects on **that host** could match, the **longest** **`mainRepoPath`** wins.

### Session table ordering

Each project’s session table and the **Other sessions** table list rows in this order:

1. **Active sessions** (`isActive` true) appear before inactive rows.
2. Within the active group and within the inactive group, rows follow **`createdAt`** descending (newer timestamps first), using ISO-8601 strings parsed with the browser **`Date`** implementation.
3. When two rows share the same comparable time, or when **`createdAt`** does not parse to a finite time, order follows **`sessionId`** lexicographically (deterministic tie-break).

The client applies **`sortSessionsForDisplay`** (`packages/tddy-session-web/src/utils/sessionSort.ts`) to the session array already held in React state after **`ListSessions`**—no additional RPC for ordering.

### Session workflow status (TUI parity)

Project session tables and the **Other sessions** table include five additional columns—**Goal**, **Workflow**, **Elapsed**, **Agent**, and **Model**—alongside ID, Date, Status, Repo, PID, and Actions. The UI renders the string fields on each **`SessionEntry`** returned by **`ListSessions`**: **`workflow_goal`**, **`workflow_state`**, **`elapsed_display`**, **`agent`**, and **`model`**. Empty or whitespace-only values display an em dash (`—`).

### Pending elicitation on session rows

Each **`SessionEntry`** carries **`pending_elicitation`** (RPC / generated client: **`pendingElicitation`**). When **`true`**, the Connection screen shows an **Input needed** badge beside the first-column session id on that row (project tables and **Other sessions**). Each **`<tr>`** exposes **`data-pending-elicitation="true"`** or **`"false"`** for tests and automation; the badge carries an accessible name (**`aria-label`**: session needs input or approval). The value comes from **`pending_elicitation`** in the session directory’s **`.session.yaml`** (**`SessionMetadata`** in **tddy-core**); the running tool is responsible for persisting that flag whenever the workflow blocks on the operator.

The daemon fills the workflow goal, workflow state, elapsed, agent, and model columns from each session directory’s **`.session.yaml`** (session identity) and, when present, **`changeset.yaml`**: the workflow goal is the matching session row’s **tag**; workflow state is **`state.current`**; the agent is the row’s **agent**; the model label is **`models[tag]`** when defined. **Elapsed** is a compact duration string produced with the same rules as the TUI status bar formatter (**`tddy_core::format_elapsed_compact`**), computed from persisted **`state.history`** timestamps (last transition whose state matches **`state.current`**, or **`state.updated_at`**). The browser shows a horizontally scrollable table when the viewport is narrower than the full column set.

While the session list includes at least one row with **`isActive`**, the client requests **`ListSessions`** every **2** seconds; when every row is inactive, the interval is **5** seconds. **`ListProjects`** continues to refresh every **5** seconds. Authentication and user mapping for **`ListSessions`** match other RPCs (GitHub token → mapped OS user → sessions base).

#### TUI vs web elapsed (QA)

- **TUI (`format_status_bar`)**: Elapsed is **`goal_start_time.elapsed()`** — an in-memory **`Instant`** from when the current workflow step started in the running **`tddy-coder`** process.
- **Web / daemon (`ListSessions` enrichment)**: Elapsed is **`format_elapsed_compact(now - step_start)`** where **`step_start`** is parsed from **`changeset.yaml`**: the **`at`** timestamp of the **last** **`state.history`** entry whose **`state`** matches **`state.current`**, or else **`state.updated_at`**. The web shows **persisted** wall-clock duration since the last recorded transition, not the in-process **`Instant`**.
- **Comparison**: When the workflow has **persisted** the latest state to **`changeset.yaml`**, web and TUI **should align** on goal, state, agent, model, and a **similar** elapsed string (same formatting rules in **`tddy_core::format_elapsed_compact`** and TUI **`format_elapsed`**). If the live process has **not yet written** **`changeset.yaml`**, the web may show an **older** elapsed or placeholders until the next **`ListSessions`** poll picks up new disk state.

### Claude Code CLI session type

When **Session type** is set to **Claude Code CLI** in the project start form, the daemon spawns a `claude` CLI process instead of a `tddy-coder` workflow:

- **Start form**: The **Session type** selector (`"tool"` | `"claude-cli"`) replaces the **Tool**, **Backend**, and **Workflow recipe** controls with a **Model** dropdown (populated from `CLAUDE_CLI_MODELS` in `constants/claudeCliModels.ts`). `StartSessionRequest` carries `session_type = "claude-cli"` and `model = <selected id>`; `tool_path`, `agent`, and `recipe` are left empty.
- **Session table**: `ListSessions` sets `agent = "claude-cli"` and `model` from `.session.yaml` metadata for these sessions. The `workflow_goal`, `workflow_state`, and `elapsed_display` columns show em dashes (`—`).
- **Connect / Resume**: When `agent == "claude-cli"` (detected via `isClaudeCliSession()`), the client skips LiveKit room setup and mounts **`ConnectedClaudeCliTerminal`** instead of the LiveKit-backed terminal. `connectSession` returns empty LiveKit fields for claude-cli sessions — no token RPC is needed.
- **Terminal I/O**: `ConnectedClaudeCliTerminal` opens a bidi gRPC `terminal_session.TerminalSessionService.StreamSessionTerminalIO` stream. The first message authenticates with `sessionToken` + `sessionId`; subsequent messages carry raw stdin bytes. Server output arrives as `SessionTerminalOutput` bytes and is written to the session terminal (`TerminalSession`). Resize events send an OSC escape sequence (`\x1b]resize;{cols};{rows}\x07`) via the same input stream.
- **`TerminalSession`**: React component (`TerminalSession.tsx`) wrapping `TerminalView` over a **terminal feed** — a `TerminalStream` (`send`, `onMessage`, `close`) plus, where the connection can serve one, a history fetcher. Buffers output received before the terminal is ready; renders an optional `ConnectionTerminalChrome` status bar when `connectionOverlay` is set. It is the same component, with the same fullscreen and overlay presentation, for every session. Implementation reference: [terminal-session.md](../../../packages/tddy-terminal-web/docs/terminal-session.md).
- **`--session-id` flag**: The daemon passes the tddy session UUID as `--session-id` to the `claude` binary so that `resume` re-attaches to the same Claude conversation thread. The worktree path is preserved across restarts; file state is not cleared on resume.

### Session workflow files (read-only RPCs and preview components)

Both RPCs belong to `session_files.SessionFilesService` (see
[session-files-service.md](../../../packages/tddy-session-files/docs/session-files-service.md)).

- **`ListSessionWorkflowFiles`**: Authenticated callers receive **`WorkflowFileEntry`** rows whose **`basename`** values identify allowlisted files present under the resolved session directory (`changeset.yaml`, `.session.yaml`, `PRD.md`, `TODO.md`). The daemon resolves **`session_id`** server-side; clients do not send filesystem paths.
- **`ReadSessionWorkflowFile`**: Returns **`content_utf8`** for one allowlisted basename under that directory. Traversal-like **`basename`** values and symlink escapes are rejected or omitted per **`session_workflow_files`** rules in **tddy-session-files**.
- **Web** (`packages/tddy-web/src/components/session/`): **`workflowPreviewKind`** classifies filenames for YAML vs Markdown vs plain preview. **`SessionFilesPanel`** lists files and previews content (Markdown as structured line blocks without raw HTML injection; YAML in a monospace **`pre`**). **`SessionMoreActionsMenu`** includes **Show files**, which opens **`SessionWorkflowFilesModal`** (list on open, read on selection). **Cypress** covers **`SessionWorkflowFiles.cy.tsx`**; **Bun** tests cover **`workflowPreviewKind`**. **`ConnectionScreen`** wires the menu and modal on project and **Other sessions** tables.

### Session deletion

- **Delete** (trash): Available for **active** and **inactive** rows. Confirm explains that a running tool process is stopped first, then on-disk data is removed. On success, **`ListSessions`** is refreshed; errors use the shared connection error area.
- **Inactive rows** also show **Resume**; **active** rows show **Connect** and **Signal** (dropdown) alongside **Delete**.
- **Orphan** table follows the same actions pattern as project session tables.

#### Per-table selection and bulk delete

- Each project session table and the **Other sessions** table keeps its own selection: a set of **`sessionId`** values independent of other tables.
- Row checkboxes and a header **select all** control use stable **`data-testid`** values scoped by table: **`session-table-select-all-{tableKey}`** where **`tableKey`** is the same composite key as the accordion (**`projectId__daemonInstanceId`** when **`daemon_instance_id`** is set on the project row, otherwise **`projectId`**), or **`orphan`** for **Other sessions**; row **`session-row-select-{sessionId}`**. The header checkbox is **checked** when every row in that table is selected, **indeterminate** when at least one but not all rows are selected, and **unchecked** when none are selected (including empty tables: unchecked, not indeterminate). The **ID** cell follows the checkbox column: it shows the short session id and, when **`ListSessions`** marks **`pendingElicitation`**, an **Input needed** badge (`data-testid="elicitation-indicator-{sessionId}"`); the row carries **`data-pending-elicitation="true"`** or **`"false"`**.
- **Delete selected** sits in the table toolbar, disabled when the selection is empty. Choosing it opens a single **`window.confirm`** whose text includes the number of sessions to delete and the same stop-then-delete explanation as single-row delete.
- The client sends one **`DeleteSession`** request per selected id in order, awaits each response, then calls **`ListSessions`** and clears that table’s selection when every **`DeleteSession`** succeeds.
- If a **`DeleteSession`** call fails after earlier calls in the same bulk operation have succeeded, the shared connection error area shows the error, **`ListSessions`** runs again, and the table’s selection retains only ids that appear in the refreshed list.
- Dismissing the confirmation dialog does not invoke **`DeleteSession`**.

Pure selection helpers live in **`packages/tddy-session-web/src/utils/sessionSelection.ts`** (Bun **`sessionSelection.test.ts`**). **`ConnectionScreen`** bulk-path logging is limited to Vite development builds (**`import.meta.env.DEV`**); the **`sessionSelection`** helpers do not emit **`console`** calls in production bundles.

The daemon **`DeleteSession`** uses the same GitHub user → OS user → **`sessions_base`** resolution as **`ListSessions`**, stops the processes the daemon holds for the session (its agent and tabs; see [Session liveness](../daemon/session-liveness.md)), then removes **`{sessions_base}/sessions/{session_id}/`**. See [daemon changelog](../daemon/changelog/) and [connection-service.md](../../../packages/tddy-daemon/docs/connection-service.md).

See [daemon project concept](../daemon/project-concept.md).

### Shared LiveKit room (`livekit.common_room`)

When the daemon sets **`livekit.common_room`** in YAML, that name is exposed to the web client as **`common_room`** in **`GET /api/config`** (with **`livekit_url`**). After GitHub sign-in, the browser joins that room with identity **`web-{githubLogin}`** and shows a **Connected participants** table on the session list screen (identity, role, joined time, **projects** — integer from participant metadata **`owned_project_count`**, or **—** when absent — **metadata**, Codex sign-in affordance, video column when applicable), refreshed from LiveKit participant events. **Connect** and **Resume** attach the coder terminal in **overlay** / **mini** first; **Expand** switches to **fullscreen** for the focused session — the presence connection stays active in the background while any terminal presentation is open.

If **`common_room`** is unset or blank, that panel is not shown and no extra LiveKit connection is made for presence.

Product reference for the count field and merge semantics: [livekit-participant-owned-projects.md](livekit-participant-owned-projects.md).

Spawned **`tddy-*`** sessions use the same configured room for **`--livekit-room`** when **`common_room`** is set; each process still uses a distinct **`daemon-{session_id}`** LiveKit identity for terminal RPC. If **`common_room`** is unset, the room name is **`daemon-{session_id}`** per session. See [daemon changelog](../daemon/changelog/).

### Per-session LiveKit room (sessions drawer)

In **`SessionsDrawerScreen`** (`#/sessions`), each attached LiveKit session owns its own
**`Room`** (joined as **`browser-{sessionId}-{ts}`**) and its own
**`TerminalSession`** instance, kept mounted in the background by the session drawer's
[per-session runtime registry](session-drawer.md#fast-session-change). Switching focus between
attached sessions is a CSS-visibility change — no LiveKit reconnect, no terminal reinit or
resize — and the switched-away terminal keeps streaming.

This per-session LiveKit room is **not** the shared **`livekit.common_room`** presence
connection. It is the session's terminal room — the same room name the coder participant
joined (**`daemon-{instanceId}-{sessionId}`**), with a distinct browser identity. The common
room presence connection stays separate and continues to drive the
[Connected participants](#shared-livekit-room-livekitcommon_room) table.

### Fullscreen terminal session chrome

The fullscreen **`TerminalSession`** view opened after **Expand** from a floating terminal or when the focused session is in **`full`** presentation uses the **connection chrome** described under [Connection chrome](#connection-chrome). **Terminate** in the dot menu, after confirmation, calls **`SignalSession`** with SIGTERM for **that** session’s id (same semantics as **Terminate (SIGTERM)** in the per-session **Signal** dropdown).

### Eligible daemons and host selection

- **`ListEligibleDaemons`**: After sign-in, **ConnectionScreen** loads eligible daemon entries (`instance_id`, `label`, `is_local`) alongside tools and projects. With **`livekit.common_room`** and LiveKit credentials configured on the daemon, the list includes the local daemon plus peers in the same room; otherwise only the local daemon appears.
- **`ListProjects`**: Each **`ProjectEntry`** includes **`daemon_instance_id`** for the owning daemon of that registry row. The daemon builds the local list from disk and may concatenate peer-sourced rows (each tagged with that peer’s **`daemon_instance_id`**) when common-room discovery is enabled; see [LiveKit peer discovery (daemon)](../daemon/livekit-peer-discovery.md).
- **Host dropdown**: Per project row, the selected host is sent as **`daemon_instance_id`** on **`StartSession`**. Empty or matching the local instance selects the local spawn path. A peer **`instance_id`** from the list routes **StartSession** to that daemon over the common-room RPC bridge. Rows are displayed with the local daemon first, then peers ordered by **`instance_id`**.
- **Session host column**: **`ListSessions`** returns **`daemon_instance_id`** per row; the UI shows it in project and **Other sessions** tables.

See [LiveKit peer discovery (daemon)](../daemon/livekit-peer-discovery.md) for configuration, trust model, and RPC semantics.

### Worktrees manager scaffolding

The **Worktrees** product area includes a **`WorktreesScreen`** (side panel of worktrees by name and size, plus the selected worktree's pane) and a **`tddy-worktree-service`** **`worktrees`** library for **`git worktree list`**, on-disk stats cache, and **`git worktree remove`**. The worktree RPCs the browser calls live on **`worktree.WorktreeService`** (served by **`tddy-worktree-service`**); shell navigation from the main app to a dedicated route is follow-up work. **`WorktreesAppPage`** does not yet align project identity with composite **`project_id` + `daemon_instance_id`** rows from **`ListProjects`**. Full operator semantics, cache layout, and test commands: [worktrees.md](worktrees.md).

## See also (development)

- [LiveKit and gRPC terminal RPC E2E](../../dev/guides/testing.md#livekit-and-grpc-terminal-rpc-e2e) — where the terminal suites live and what they link.

## Future Scope

- **Per-terminal zoom scoping**: with multiple embedded terminals, font zoom bridge listeners should remain scoped per session (see package reference **terminal-zoom.md**).
- Authentication and access control
- Session persistence and reconnection
