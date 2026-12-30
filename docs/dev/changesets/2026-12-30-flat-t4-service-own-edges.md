# 2026-12-30 — The terminal service off the TUI, its presenter suites in a wiring part

**Type:** Refactor

PR #1619 (`#flat-t4` 51) cuts the allowlist rows `P243` (`tddy-service` -> `tddy-tui`) and `T28` (`tddy-service` ->
`tddy-workflow-recipes`, tests).

- `packages/tddy-tui/api` holds `VirtualTuiSession`, `VIRTUAL_TUI_REPAINT_REQUEST` and the `VirtualTuis` port, one
  method, `open`.
- `TerminalServiceVirtualTui` takes an `Arc<dyn VirtualTuis>`. `tddy-tui` implements the port as
  `PresenterVirtualTuis`, and `tddy-coder` builds it from the filesystem, view factory and mouse flag.
- `tddy_tui::start_virtual_tui_session` replaces `tddy_service::start_virtual_tui_session`. `tddy-tui-testkit`'s
  library no longer depends on `tddy-service`.
- The suites that run a real `TddRecipe` are in `packages/tddy-service/whole/wiring-tests`, with their assertions
  unchanged. A new suite covers the terminal service over a scripted port.
- One trace line, written when a virtual TUI starts, has the log target `tddy_tui` instead of `tddy_service`.

## Decisions

- **The port does not mention `ViewConnection`.** That type belongs to the presenter's implementation, which has no
  api, so the view factory is a field of `tddy-tui`'s implementation of the port. A presenter api is separate work
  (`P242`, `P385`).
- **The port belongs to `tddy-tui`,** the module that does the work.
- **`tddy-coder` builds the implementation.** It creates the view factory and may already name `tddy-tui` (`P84`).
- **The recipe suites move whole, with no stub recipe.** They check that a real workflow's events reach a view.
