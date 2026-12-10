# 2026-12-10 — A fresh supervised install serves a default agent
**Type:** Fix

`daemon.yaml.production` now lists a default `allowed_agents` — `claude`, `claude-acp`, `cursor`, `codex`, `opencode` (the dev list minus the `stub` test double and the bundle-gated `codex-acp`) — and re-running install adds that list once to an existing `daemon.yaml` that has no `allowed_agents:` key. An operator's own list is never touched. A fresh host therefore serves an agent before any operator editing. Tests: `a_fresh_install_serves_the_default_agents` and `a_reinstall_adds_default_agents_only_where_none_are_configured` in `packages/tddy-e2e/tests/install_supervisor.rs` (34 passing in that suite).
