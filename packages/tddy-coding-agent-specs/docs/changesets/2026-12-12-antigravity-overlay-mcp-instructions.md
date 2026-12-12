# 2026-12-12 — Antigravity overlay MCP, instructions delivery, and `--add-dir` deduplication

**Type:** Feature

`#agy-orchestrator` 3/4 ([#1215](https://github.com/uppin/tddy-coder/pull/1215)).

- Added `McpSlot::OverlayDir` and `McpFormat::AntigravityMcpJson` (`timeoutSeconds: -1`, `background: "always"` on `WaitSessionWatchEvents`, `WaitProjectNotifications`, and `WaitForTask`) in `spec/slot_shapes.rs` and `slots/mcp.rs` (plus `AntigravityMcpJson` and `OverlayDir` arms in `slots/headless_mcp.rs`).
- Added `OverlayInstructionsSlot` (`InstructionsSlot::overlay_file`) in `spec/slot_shapes.rs` and `read_overlay_prompt_file` / `read_overlay_prompt_file_on` in `slots/instructions.rs`.
- Added `SlotInputs::session_id`, `SlotError::UnboundSessionId`, `expand_overlay_dir_template`, and `push_flag_pair_dedup` in `slots/mod.rs` so hooks, MCP, and `AGENTS.md` share a single `--add-dir <workdir>/.tddy/agy/<session_id>` flag.
- Updated `specs/antigravity.yaml` with `mcp: { kind: overlay-dir, ... }`, `instructions.overlay_file`, and `capabilities: [hooks, managed_workflow, operator_notify]`, pinned by `tests/antigravity_managed_overlay_acceptance.rs`.

See [coding-agent-specs.md](../coding-agent-specs.md) and the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-managed-workflow.md).
