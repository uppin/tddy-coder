# 2026-12-12 — Antigravity orchestrator settings permissions slot

**Type:** Feature

`#agy-orchestrator` 4/4 ([#1217](https://github.com/uppin/tddy-coder/pull/1217)).

- Added `ToolSlot::SettingsPermissions` with `SettingsPermissionsSlot { flag, filename }` in `spec/slot_shapes.rs`.
- `slots/mod.rs` renders allow and deny values for the same settings file into one `--settings <scratch_dir>/agy-settings.json` flag pair, and `slots/tools.rs` renders its JSON (`altScreenMode`, `trustedWorkspaces`, `permissions.allow` and `permissions.deny`).
- Updated `specs/antigravity.yaml` so `tool_allow` and `tool_deny` use the settings slot, and declared the `project_home_main` capability.

Pinned by `tests/antigravity_orchestrator_settings_acceptance.rs`. See [coding-agent-specs.md](../coding-agent-specs.md) and the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-orchestrator-mode.md).
