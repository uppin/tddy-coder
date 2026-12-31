# tddy-tui — Architecture

## Role

`tddy-tui` implements the ratatui view layer for `tddy-coder`: key events map to `UserIntent`, local `ViewState` tracks scroll and UI buffers, and `draw()` renders activity log, dynamic area, status bar, prompt bar, and footer row.

## Layout and bottom chrome

`layout::layout_chunks_with_inbox` splits the terminal into **eight** vertical regions: activity, spacer, dynamic (inbox / questions / slash menu), status, **one empty row** (separator between status and the block below), optional debug log, prompt, and **footer** (single row). `mouse_map::LayoutAreas` carries `activity_log`, `dynamic_area`, `status_bar`, `prompt_bar`, `footer_bar`, and `enter_pane`. In `AppMode::Running` with non-empty `running_input`, `render::paint_user_prompt_activity_strip` paints the last activity line as a white-on-dark-grey `> …` strip. `mouse_map::enter_button_rect` and `render::paint_enter_affordance` use the same three-column-wide rectangle to the right of the prompt text (margin `ENTER_STRIP_MARGIN_COLS`): it starts on the **first row below the status bar** (empty row plus any debug rows above the prompt chunk), spans prompt **text** lines and the footer, and excludes the bottom prompt rule row when the prompt chunk is multi-line. Light box-drawing characters and **U+23CE** on the first prompt text row; when `TDDY_E2E_NO_ENTER_AFFORDANCE` is set, overlay paint is skipped.

## Activity log (user prompts)

For **`ActivityKind::UserPrompt`** entries, `render::draw` builds a fixed **three-row** block in the activity pane: **row one** is an empty padded line inside the styled panel; **rows two and three** carry hard-wrapped text (with an ellipsis on the third row when content exceeds two text rows). The block is inset with **one blank line** above and below and **one column** of margin on the left and right. Panel background **`Rgb(85, 85, 85)`**; text **`Rgb(255, 255, 255)`** with **bold**. Other activity kinds render as plain `Paragraph` lines without this treatment.

## Status bar

The status bar is a single `Paragraph` line. Text is built by `render::status_bar_text_for_draw`, which:

- Resolves the activity character via `status_bar_activity::activity_prefix_char_for_draw` (spinner frames in agent-active `Running` mode; multi-phase ·/•/● heartbeat in user-question and other non-running modes that use idle treatment).
- Resolves displayed goal elapsed via `status_bar_activity::display_elapsed_for_goal_row` (live elapsed in agent-active mode; frozen snapshot in clarification waits when anchored).
- Resolves the visible session segment via `ui::first_hyphen_segment_of_workflow_session_id` from `PresenterState::workflow_session_id`.
- Uses `ui::format_status_bar_with_activity_prefix` when goal and state are present, or `ui::format_status_bar_idle` for the idle tail, then `ui::prepend_activity_to_status_line` to prefix activity and segment, then `render::inject_worktree_into_status_line` to weave in `PresenterState::active_worktree_display` before `Goal:` when set.

`ViewState` holds `spinner_tick` (advanced only in agent-active modes), frozen elapsed and idle animation anchors keyed to mode transitions, and related fields documented in `view_state.rs`.

`VirtualTui` calls the same `draw()` function so local and remote frames match. Its periodic re-render interval comes from `status_bar_activity::virtual_tui_periodic_render_interval` (short interval for agent-active animation, about one second in clarification waits). Cursor-only frame bytes are throttled against a minimum interval when CSI differencing indicates only cursor motion or visibility toggles.

**Full repaints.** A render after the buffers were cleared — the first one, a resize
(`\x1b]resize;{cols};{rows}\x07`), or a **repaint request** (`VIRTUAL_TUI_REPAINT_REQUEST`,
`\x1b]repaint\x07`, at the front of the input buffer) — is sent led by `\x1b[2J\x1b[H`. A repaint
request clears the buffers without touching the grid: it never resizes. `TerminalServiceVirtualTui`
sends each such frame as a snapshot, prefixed with RIS, which resets the client's mouse tracking — so
with `--mouse` the VirtualTui re-sends `EnableMouseCapture` after every full repaint.

## Markdown viewer (plan tail)

`AppMode::MarkdownViewer` uses a wrapped `Paragraph` for the activity area. Scroll limits derive from `Paragraph::line_count` with the same `Wrap { trim: true }` settings as render (via ratatui `unstable-rendered-line-info`). Approve/Reject labels append to the markdown `Text` only after the view marks end-of-markdown-scroll; they scroll with the document instead of a reserved footer strip.

## Prompt caret

`render::editing_prompt_cursor_position` returns a terminal cell when the active mode is typing in the prompt bar; `draw` calls `Frame::set_cursor_position`. The local `event_loop` runs crossterm `Show` after `draw` when that position is present.

## Module map (reference)

| Module | Responsibility |
|--------|----------------|
| `layout` | Vertical splits including activity, dynamic, status, gap, debug, prompt, footer |
| `mouse_map` | `LayoutAreas`, `enter_button_rect`, pointer hit-testing |
| `status_bar_activity` | Agent-active vs idle rules, displayed elapsed, activity glyph, VirtualTui periodic interval |
| `ui` | Elapsed formatting, status line strings, session segment rules, activity prefix |
| `render` | Frame layout, `draw`, question/inbox/plan/error sub-renderers |
| `view_state` | Spinner tick, scroll offsets, selection indices, frozen status anchors |
| `virtual_tui` | Headless terminal, input parsing, `apply_event`, frame diff + cursor-only throttle; `VIRTUAL_TUI_REPAINT_REQUEST` |
| `event_loop` | Crossterm loop, optional external intents and byte capture, caret `Show` when editing |
| `virtual_tui_session` | `start_virtual_tui_session` (channels and thread of one `VirtualTui`) and `PresenterVirtualTuis` |

## Interface (`api/`)

`tddy_tui::api` holds what a transport names to stream a virtual TUI without rendering one: `VirtualTuiSession` (input
and output channels, shutdown flag), the `VirtualTuis` port (`open`, `None` when there is no view to attach to) and
`VIRTUAL_TUI_REPAINT_REQUEST`. `PresenterVirtualTuis` implements the port over one presenter's view factory, its
filesystem and the mouse flag; `tddy-coder` builds it and hands it to `tddy-service`'s terminal service.

## Related packages

- **tddy-core**: `PresenterState`, `PresenterEvent`, workflow events, `AppMode`
- **tddy-service / gRPC**: terminal byte streaming consumes the same render output as the local TUI, through the
  `VirtualTuis` port; it depends on the interface only

## Further reading

- [Feature: TUI status bar](../../../../docs/ft/coder/tui-status-bar.md)
- [Feature: Activity log streaming](../../../../docs/ft/coder/activity-log-streaming.md)
- [Changesets](./changesets/)
