# Initial discovery — the live terminal keeps a bounded scrollback (`#term-buffer`)

**Date:** 2026-12-11
**Changeset:** [2026-12-11-term-buffer-live-scrollback.md](./2026-12-11-term-buffer-live-scrollback.md)
**Base explored:** master `1e80dff69`

## Combined conclusions

- The live pane is pinned at `scrollback: 0` (`TerminalView.tsx:51` default; `TerminalSession.tsx` passes none); the handle already exposes viewport/scrollback reads and `scrollToBottom` (`terminal/types.ts`), so the pill needs no engine change.
- xterm.js routes the wheel itself: with scrollback present, a normal-screen wheel scrolls the viewport; the alternate screen never adds scrollback and reports to a mouse-tracking program.
- `scripts/wheel-tui/wheelTuiApp.ts` is the pattern for a pure, tick-driven simulator usable from Cypress drivers and Storybook.
- Storybook stories: `packages/tddy-storybook/src/tddy-terminal-web/`; e2e specs: `packages/tddy-web/cypress/e2e/terminal-stories.cy.ts` pattern (`cy.visit('/iframe.html?id=…')`).

## Exploration 1 — whole-work discovery (copied in full from the streak's whole-work dump)

### Whole-work combined conclusions

- **Agents run in tmux with `mouse off`**: the browser sees tmux's alternate screen without mouse tracking and converts the wheel into arrows; Claude (fullscreen renderer, its own mouse tracking) reads them as prompt history. Only tddy's own options are `allow-passthrough`, `remain-on-exit`, `set-clipboard` (from `external`). `mouse` is session-scoped (target `=name:`); `history-limit` only reaches panes created after it is set (tmux 3.6a probe).
- **Server**: PTY → `TerminalCapture` (64 KiB ring, avt screen with no scrollback) → broadcast; SNAPSHOT opens + resync-on-gap; SGR input reaches the tmux client untouched. No server change is needed for the web buffer work.
- **Web**: every attached session's panes stay mounted (`display:none`), two xterm.js terminals per pane (live `scrollback: 0`, page 50,000), one WebGL context each; `TerminalSession` owns its feed subscription and closes the stream on unmount; the xterm `Terminal` is created in `open(container)`. xterm.js owns wheel routing. Live `scrollback: 0` was a deliberate ghostty-era duplicate-pane mitigation (lazy-scroll PRD).
- **Test seams**: `scripts/wheel-tui/wheelTuiApp.ts` + `wheelTuiSessionDriver.tsx` (fake feed); `tests/tmux_clipboard.rs` (real tmux, private `TMUX_TMPDIR`); Storybook e2e specs live in `packages/tddy-web/cypress/e2e/`.
- **Backlog**: native-scrolling-model (⚠ n1), mobile touch gap (⚠ n1), feed leftovers (⚠ n3), typecheck entries (⚠ n1/n3), detached-tmux recording (ℹ n2), agent-launch tmux tests red on macOS (⚠ n2), `tmux.rs` over budget without a record (n2), `SessionMainPane.tsx` oversized record (⚠ n3). No claimed code issue in the path.

### Whole-work exploration 1 — server side: tmux launch, byte flow, history ring, server VT (Explore agent, very thorough)

### Grep sequence
1. `grep -rnE 'set-option|"set -g|set -g |"mouse"|\bmouse\b|alternate-screen|terminal-overrides|terminal-features|history-limit|tmux\.conf|default-terminal'` (*.rs *.sh *.proto *.toml *.conf, packages)
2. `grep -rnE '"(mouse|history-limit|alternate-screen|terminal-overrides|terminal-features|default-terminal|escape-time|focus-events|extended-keys|set-titles|status)"' --include='*.rs'`
3. `grep -rnE 'copy-mode|capture-pane|send-keys|resize-window|resize-pane|refresh-client|window-size|aggressive-resize'`
4. `grep -rnE '"TERM"|TERM=|"COLORTERM"|xterm-256color|TERM_PROGRAM|tmux-256color|screen-256color'`
5. `grep -rnE 'tmux_attach_argv|tmux_new_session_argv|start_agent_tmux_session|enable_tmux_clipboard|agent_new_session_args|capture_final_screen'`
6. `grep -rlnE 'Terminal|terminal' --include='*.proto'`; rpc/message list of `terminal_session.proto`
7. `grep -nE 'rpc .*Terminal|message .*Terminal|Snapshot'` on `packages/tddy-service/proto/*.proto`
8. `grep -rnE 'resize|Resize'` in tddy-pty/src, tddy-terminal-rpc/src
9. capacity constants grep in tddy-task, terminal-rpc, pty, session-lifecycle
10. server VT grep (`avt::`, `vt100`, `alacritty_terminal`, `ghostty`)
11. capture append / TerminalSession impl grep
12. `PtyHandle`, `send_input`, `resize`, `strip_resize`
13. `snapshot`, `StreamTerminalIO` in terminal crates
14. web: `StreamReplayMode.|getTerminalHistory|requestSnapshot|scrollback`
15. web: `alternate|hasMouseTracking|mouseTracking|isMouseReporting|wheel`
16. docs/code-issues listing and Claimed-by scan; todo/1-WIP scan for tmux|scrollback|wheel|TerminalCapture
17. `find . -iname '*tmux*.conf'`; repo-wide `mouse on|set -g mouse|history-limit|terminal-overrides|terminal-features`

### Q1 — tmux launch and options
- `packages/tddy-cli-sessions/src/tmux.rs` (997 lines). Module doc 5–11: client announces OSC 52 with `-T clipboard`; agent session gets `allow-passthrough` on its window; server `set-clipboard` upgraded `external`→`on`; "The user's `~/.tmux.conf` is never touched."
- `tmux_attach_argv` 70–79: `[bin,"-T","clipboard","attach-session","-t","={name}"]`. `tmux_new_session_argv` 98–110: `new-session -A -s name -c worktree`.
- Names: `agent_tmux_session_name` 257–262 `tddy-<session_id>`; `agent_tab_tmux_session_name` 275–281 `tddy-<sid>-<tid>`.
- `agent_new_session_args` 286–298: `new-session -d -s name -c worktree -- command…`.
- Option builders: `allow_passthrough_args` 306–314 (`set-option -t =<name>: allow-passthrough on`); `show-options -s set-clipboard` 318–324; `set_clipboard_on_args` 331–338; upgrade only from `external` (353).
- `start_agent_tmux_session` 369–411: pane env file → `new-session -d` → optional `keep_pane_after_exit` (`remain-on-exit on`) → `enable_tmux_clipboard` (failure logged) → `pane_pid`.
- `kill_tmux_session` 484, `has-session` 519, `pane_pid` 529–553, `run_tmux_as_user` 616 (runs tmux as the OS user, via the brokered runner when set).
- `tmux/pane.rs`: `remain_on_exit_args` 10–18; `capture_pane_args` 23–32 (`capture-pane -p -S - -t =name:`); `capture_final_screen` 36–46 (exit hook only); `pane_state` 61.
- Remote/target: `tddy-agent-launch/src/remote_agent_launch/target_tmux_tab.rs:92-101` `exec tmux -T clipboard new-session -A -s <name> [inner]`; 113–119 shell clipboard fragment.
- Callers of `start_agent_tmux_session`: `tddy-agent-launch/src/cli_harness_tmux.rs:73` (main agent); `tddy-session-lifecycle/src/connection_service/svc_terminal_ports/recorded_tabs.rs:223` (agent-in-tmux tab), `:141,157` (attach / tmux-new tab argv); `tddy-agent-launch/src/opencode_cli_spawn/restore_tabs/roster.rs:354`; `tddy-cli-sessions/src/tmux_location.rs:111` (`HostTmux::attach_client`).
- Every non-test `set-option`: `allow-passthrough on` (window), `remain-on-exit on` (window), `set-clipboard on` (server, only from `external`). **`mouse`, `history-limit`, `alternate-screen`, `terminal-overrides`, `terminal-features`, `default-terminal` are never set; no `*tmux*.conf` in repo.**
- `docs/dev/changesets/2026-11-25-tmux-clipboard-forwarding.md:34`: "with the default `mouse off` the browser selects natively, and with `mouse on` tmux's copy-mode copies are emitted". `2026-11-02-session-tabs-tmux-attach.md:32`: per-client `-T clipboard` chosen over editing the user's server.
- TERM: `tddy-pty/src/terminal_variables.rs:9-10` `TERM=xterm-256color`, `COLORTERM=truecolor` on every PTY child (the tmux client). Inside the pane tmux sets its own TERM; `spec_launch.rs:367` keeps `TERM, COLORTERM, TMUX, TMUX_PANE` from the pane. Remote agents `remote_agent_launch.rs:86` and sandbox (`runner_env.rs:11`, `runner.rs:1143`) use xterm-256color.
- Unrelated: `tddy-daemon-kernel/src/config.rs:130-132` `spawn_mouse` (tddy TUI `--mouse`).

### Q2 — bytes to the web, input back
- `tddy-terminal-rpc/proto/terminal_session.proto`: `TerminalSessionService` 10–38: `StreamSessionTerminalIO` (bidi, 13), `StreamTerminalOutput` (15), `SendTerminalInput` (16), `GetTerminalHistory` (stream chunks, 23), Start/Stop/List, `ListTmuxSessions` (32), `ClaimTerminalControl`, `WatchTerminalControl`.
- `SessionTerminalInput` 40–72: data, terminal_id, control_token, input_offset, mode, from_offset, initial_cols/rows, `request_snapshot = 11`.
- `SessionTerminalOutput` 74–118: data, acked_input_offset, start/end_offset, at_oldest, session_id, terminal_id, `snapshot = 8`, snapshot_rows/cols, refused_input_offset, input_refusal.
- `StreamReplayMode` 148–162: TAIL, FROM_OFFSET, SNAPSHOT (first frame = snapshot of visible state, then offset-stamped live).
- `GetTerminalHistoryRequest` 169–182 (from/until offset, max_bytes); `TerminalHistoryChunk` 184–195 (at_oldest, at_end).
- Room wire: `tddy-service/proto/terminal.proto` `TerminalService.StreamTerminalIO`; served by `tddy-cli-sessions/src/cli_session_manager/pty_terminal_service.rs:24-60` (snapshot open, no raw replay) and `tddy-service/src/terminal_service.rs`.
- Web opens SNAPSHOT: `tddy-session-web/src/GrpcSessionTerminal.tsx:257`, `tddy-terminal-web/src/rpc/terminalFeed.ts:148`.
- tmux agent path: detached tmux session, then a normal PTY running `tmux -T clipboard attach-session -t =<name>` (`cli_session_manager/tmux_terminal.rs:13-73` → `attach_terminal_at_location` → `location.attach_client` → `spawn_tool_on`; `tmux_main.rs:18`). From there identical to a plain PTY tab: browser receives **tmux's redraw stream**.
- PTY→capture→broadcast: `tddy-pty/src/runtime.rs` 28–29 (`DEFAULT_TERM_ROWS=24`, `DEFAULT_TERM_COLS=220`), 300, 515–520; `tddy-task/src/task_channel.rs:150-155` append under capture lock then broadcast (sequence point); `CHANNEL_BROADCAST_CAPACITY = 256`.
- `PtyHandle` `cli_session_manager/pty_handle.rs:24-55`. Adapters `tddy-session-lifecycle/src/terminal_session_adapter.rs:44,104`; `tddy-coder/src/session_participant/terminal_session_adapter.rs:32`. Trait `tddy-terminal-rpc/src/session.rs:51-112`.
- Ring: `tddy-task/src/terminal_capture.rs:74` `CAPTURE_LIMIT_BYTES = 64 * 1024`; front-trimmed, absolute offsets (49–70); `evict_to_limit` 246–262; `MAX_SEQUENCE_CHASE_BYTES = 1024` (82); `replay_last` 269, `replay_before` 292, `replay_from` 325.
- `bridge.rs:34` `DEFAULT_INITIAL_FRAME_BYTES = 8 KiB` (also default history `max_bytes`, 758); `:52` `TERMINAL_OUTPUT_CHANNEL_CAPACITY = 64`.
- Recording: `tddy-task/src/capture_recording.rs:1-25` same window on disk every 30 s; served for stopped terminals by `service/recorded_history.rs`.
- Snapshot open `bridge.rs:253-254` → `open_snapshot` 397–426 (refuse unknown grid; resize if allowed; `snapshot_and_subscribe` under capture lock; send snapshot; `spawn_live_bridge` stamped). Lag or `request_snapshot` → fresh snapshot (`send_resync` 566). `TerminalCapture::snapshot` 128–142 = `RIS + portable_dump(avt dump) + mode restores`. Legacy TAIL/FROM_OFFSET 263–382 with `mode_prologue` 384–394. Service zeroes initial grid without the lease (`service.rs:190-191,223-224`).
- Input: `bridge.rs:683-749` forwarder (lease check → `send_input`); unary 806–829. `pty_handle.rs:113-122` strips the resize OSC (`tddy-pty/src/resize.rs:15`, `\x1b]resize;{cols};{rows}\x07`) and writes the rest raw to stdin — **SGR mouse reports reach the tmux client untouched; no server-side mouse translation**.
- `send-keys`/`copy-mode` only in tests: `tddy-cli-sessions/tests/tmux_clipboard.rs:56-73,234-258`; `tddy-session-lifecycle/tests/cli_harness_tmux_acceptance.rs:618,649`.

### Q3 — server VT
- `avt` 0.18 (`tddy-task/Cargo.toml:17`) in `TerminalCapture` (`terminal_capture.rs:61`); `new_screen` 677–684 `scrollback_limit(0)` ("a snapshot carries the visible grid only, and the ring already holds the raw history"); default 80×24 until resize; `feed_screen` 202–225; `text_grid` 152–175.
- `EscapeParser`/`InputModes` 345–410 tracks mouse modes `[1000,1002,1003,1005,1006,1015,1016]` (31), 1004/2004 (38), alt screen `[47,1047,1049]` (41), keypad, DECSCUSR.
- `screen_dump.rs:135-141` scratch avt. `vt100` 0.15 dev-dep only. No ghostty/alacritty on the server; client is xterm.js since `drop-ghostty` (2026-11-08).

### Q4 — tmux copy-mode / scrollback
- No production code drives copy-mode, sets history-limit, or send-keys. Only `capture_final_screen` (`-S -`) in the exit hook (`tmux_exit_hook.rs:66-67,166`; `cli_harness_tmux.rs:386`).
- tmux scrollback = server default `history-limit` (2000 stock, or the user's conf).
- Web wheel/touch routes: `docs/ft/web/web-terminal.md:201`, `terminal-replay-lazy-scroll.md:82,152-162,292,435-443`; `useTerminalTouchScroll.ts:60-78`, `types.ts:97-98`: tui-mouse (SGR 64/65), tui-keys (arrows on alt screen without tracking), viewport. With tmux `mouse off` (no DECSET mouse) on the alt screen, wheel over a tmux tab becomes arrows to tmux → pane program (inferred, untested).

### Q5 — docs and code issues
- `tddy-cli-sessions/docs/`: `module-layout.md`; tmux changesets (2026-10-19 … 2026-12-11). Code issues: `complexity-pty-spawn-spawn-tool-on.md` (Open — regressed 2026-12-08; unclaimed), `oversized-file-pty-spawn.md` (Open).
- `tddy-terminal-rpc/docs/`: `terminal-session-service.md`; code issues `complexity-bridge-open-replay-ack-live.md`, `complexity-bridge-spawn-live-bridge.md`, `complexity-local-pty-relay-spawn-stdin-pump.md`, `oversized-file-bridge.md` (829/500) — all unclaimed.
- `tddy-terminal-web/docs/`: no `code-issues/` directory (never analyzed). Docs: README, terminal-connection-chrome, terminal-engine, terminal-file-upload, terminal-osc52-clipboard, terminal-presentation, terminal-session, terminal-zoom, xterm-engine.
- `tddy-task/docs/`: `terminal-capture.md`; code issues `complexity-terminal-capture-feed.md`, `oversized-file-terminal-capture.md` (697/500) — unclaimed.
- `tddy-pty/docs/code-issues/`: three, deferred by user 2026-11-10, unclaimed.
- No terminal/tmux code issue carries `Claimed by:`.
- `docs/ft/daemon/terminal-sessions.md:160-185` — tmux tabs: "**No tmux option on the user's server is changed.**"; `session-liveness.md`; `claude-cli-session.md:731-740` fullscreen renderer (`CLAUDE_CODE_NO_FLICKER=1` in built-in `claude.yaml` `run.env`: DECSET 1049, 1000/1002, 1006).
- Related todo: `2026-10-24-reattach-does-not-replay-the-alternate-screen.md`, `2026-07-28-terminal-native-scrolling-model.md`, `2026-07-28-terminal-lazy-scroll-up-livekit-transport-unified-surface.md`, `2026-11-03-detached-tmux-agent-output-is-not-recorded.md`, `2026-08-29-mobile-terminal-touch-two-gaps-left-open.md`, `2026-11-02-tmux-listing-and-tab-use-two-privilege-drops.md`, `2026-11-21-tmux-agent-keeps-hooks-of-an-exited-daemon.md`, `2026-11-28-agent-launch-tmux-tests-red-on-macos.md`. Stale WIP: `docs/dev/1-WIP/2026-10-09-terminal-manual-history-toggle.md` (names files under `packages/tddy-web/src/components/GhosttyTerminalSession.tsx`, which no longer exist).

### Whole-work exploration 2 — web side: mounting, double buffer, wheel (planner, by hand)

Files read in order: `packages/tddy-terminal-web/src/TerminalSession.tsx` (484), `docs/terminal-session.md`, `src/session/useHistoryDoubleBuffer.ts` (185), `src/session/useFeedStream.ts`, `packages/tddy-session-web/src/SessionMainPane.tsx` 140–200, `src/SessionRuntime.tsx` 1–60, 260–426, `src/GrpcSessionTerminal.tsx` (grep), `src/engine/xtermEngine.ts` 1–80, `src/terminal/useTerminalTouchScroll.ts` 1–80, `docs/ft/web/terminal-replay-lazy-scroll.md` 407–470, `docs/dev/todo/2026-07-28-terminal-native-scrolling-model.md`.

- `SessionMainPane.tsx:148-189`: one `SessionRuntime` per attached session, all mounted; backgrounded ones `display:none`, still subscribed.
- `SessionRuntime.tsx:300-372`: Agent pane (`TerminalSession` on `agentTerminalFeed` when the connection carries media, else `GrpcSessionTerminal`), one `GrpcSessionTerminal` per bash/tmux tab, one `SessionChildRuntime` per attached child conversation — all kept mounted and streaming.
- `TerminalSession.tsx`: two `TerminalView`s per pane — live (`scrollback` default 0, `TerminalView.tsx:51`) and page (`PAGE_SCROLLBACK = 50000`, line 59, grey `HISTORY_THEME` + `HISTORY_FILTER`). Feed bytes arrive through `useFeedStream` (held in `outputBufferRef` until `onReady`); `currentOffsetRef` carried across opens.
- `useHistoryDoubleBuffer.ts`: `startForwardFill` pages `TerminalHistoryForwardLoader` into the page terminal; affordances `Load earlier output` / `View history` / `Back to live`; hidden while `tuiOwnsNavigation` (alt screen or mouse tracking) — recomputed via `onWriteParsed`.
- `xtermEngine.ts`: WebGL addon per terminal, DOM fallback on context loss; xterm.js itself routes the wheel (mouse-tracking → report; alt screen → arrows; normal → viewport). No component wheel listener (lazy-scroll PRD decision "The emulator owns wheel routing").
- `useTerminalTouchScroll.ts`: touch mirrors the three routes (tui-mouse SGR via `useSendWheelSgrAt`, tui-keys arrows, viewport), sampled at touchstart.
- Lazy-scroll PRD Decisions: **live `scrollback: 0` is the deliberate duplicate-pane mitigation**; double buffer exists because xterm.js has no prepend API; "Live terminal always mounted & streaming".
- Claude runs its fullscreen renderer (`CLAUDE_CODE_NO_FLICKER=1`): alt screen + mouse tracking 1000/1002/1006. Inside tmux with `mouse off`, tmux does not forward mouse modes to xterm.js, so xterm.js sees tmux's alt screen with no tracking and turns the wheel into Up/Down arrows → tmux → Claude reads them as prompt-history navigation. With tmux `mouse on`, tmux enables SGR tracking on its client, xterm.js reports the wheel, and tmux forwards it to Claude (`mouse_any_flag`) or enters copy-mode for a non-tracking program — the same thing a plain terminal does.

### Whole-work exploration 3 — tmux 3.6a probes on a private socket (`tmux -L tb-probe-$$ -f /dev/null`)

Commands run (planner, 2026-12-11):
1. `new-session -d -s p -- sh -c 'sleep 30'`; `set-option -t =p history-limit 10000` → **`no such session: =p`** (a bare `=name` session target is refused by `set-option` on 3.6a).
2. `set-option -t p history-limit 10000` → ok; `display -p -t p: '#{history_limit}'` → **2000** (the existing pane keeps the limit it was created with); `new-window -t p:` then display → **10000** (only panes created after the option see it).
3. `set-option -t p mouse on`; `show-options -t p mouse` → `mouse on`; `show-options -g mouse` → `mouse off`; a second session `q` shows no session value (inherits global off). **`mouse` is session-scoped and leaves other sessions alone.**
4. `set-option -t =p: mouse on` → ok (`=name:` exact target works for a session option, as `allow_passthrough_args` already uses for window options).

Consequence for n2: `mouse on` can be applied after `new-session` (it is read per event). `history-limit` cannot reach the agent's first pane by a later `set-option`; the pane must be created after the session carries it (e.g. a placeholder first window, or setting it in the same tmux command sequence before the pane exists) — a mechanism n2's contract must pin with a real-tmux test. Raising the server's global value is ruled out (the operator chose tddy-created sessions only).

