# 2026-12-18 — Headless Codex pointer moves to the scratch dir with --session-file

**Type:** Architecture Change

`#session-isolation` 4/5 ([#1246](https://github.com/uppin/tddy-coder/pull/1246)).

- `coding_agent_launcher/headless.rs`: `write_conversation_pointer` writes `<scratch_dir>/session.json` (owner-only, removed with the directory) and the inline-MCP Codex registration passes `--session-file <scratch_dir>/session.json` in the server's args instead of relying on the server's cwd; no `.tddy/session.json` in the conversation dir.
- Docs: [coding-agent-launcher.md](../coding-agent-launcher.md). Tests: `coding_agent_launcher/headless_tests.rs`, `tests/cli_spec_features_acceptance.rs`, `tests/headless_subagents_from_spec_acceptance.rs`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-home-session-pointer.md).
