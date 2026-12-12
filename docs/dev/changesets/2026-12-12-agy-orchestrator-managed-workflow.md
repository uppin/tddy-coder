# 2026-12-12 — Antigravity managed workflow via per-session MCP and prompt overlay

**Type:** Feature
**PR:** [#1215](https://github.com/uppin/tddy-coder/pull/1215) (`#agy-orchestrator` 3/4)
**Scope:** `tddy-coding-agent-specs`, `tddy-agent-launch`, `tddy-session-lifecycle` (plus `SlotInputs::session_id: None` updates in `tddy-sandbox-app`, `tddy-session-driver`, and `tddy-session-split`)

Enables `managed_workflow` and `operator_notify` for `antigravity-cli` (`specs/antigravity.yaml`) via the per-session `<worktree>/.tddy/agy/<session_id>/` `--add-dir` overlay:

- **`tddy-coding-agent-specs`**: adds `McpSlot::OverlayDir`, `McpFormat::AntigravityMcpJson` (`timeoutSeconds: -1`, `background: "always"` on `WaitSessionWatchEvents`, `WaitProjectNotifications`, and `WaitForTask`), `OverlayInstructionsSlot` (`InstructionsSlot::overlay_file` writing `AGENTS.md`), `SlotInputs::session_id`, `SlotError::UnboundSessionId`, and `--add-dir` deduplication (`push_flag_pair_dedup`), and declares `capabilities: [hooks, managed_workflow, operator_notify]` in `specs/antigravity.yaml`.
- **`tddy-agent-launch`**: registers `tddy-tools --mcp` for `McpSlot::OverlayDir` in `carry_on_the_tool_server`, passes `session_id` through `HostLaunchSlots` on start and resume, and splits `opencode_cli_spawn/resume.rs` (`727 → 728 → 490` production lines) into `resume/tmux_probe.rs` (90 lines) and `resume/session_record.rs` (180 lines) via `tddy-tools restructure`.
- **`tddy-session-lifecycle`**: adds `tests/antigravity_managed_acceptance.rs` verifying managed start and resume overlay rendering and secret isolation.

Code issues closed: `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md` — split `opencode_cli_spawn/resume.rs` from `727 → 728 → 490` production lines (under the 500-line budget).

Code issues kept (`⚠ DURING`): `packages/tddy-agent-launch/docs/code-issues/complexity-cli-agent-steps-wire-session-agent.md` remains untouched (`wire_session_agent` stayed 96 lines).

Shipped docs:
- [Coding agent specs](../../packages/tddy-coding-agent-specs/docs/coding-agent-specs.md)
- [Agent launch module layout](../../packages/tddy-agent-launch/docs/module-layout.md)
- [Session lifecycle test suites](../../packages/tddy-session-lifecycle/docs/test-suites.md)
- [Managed codebase workflow](../../docs/ft/coder/managed-codebase-workflow.md)
- [Claude CLI session](../../docs/ft/daemon/claude-cli-session.md)
