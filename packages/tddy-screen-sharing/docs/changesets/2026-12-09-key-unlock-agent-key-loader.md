# 2026-12-09 — The screen-sharing prompt double answers issue_with

**Type:** Feature

`#key-unlock` node 1 (PR #1187). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-agent-key-loader.md).

The screen-sharing test double of `HostPromptRegistry` implements `issue_with` by delegating to
its own `issue` (the default lifetime), keeping the suite's shape while the registry's real
in-memory body gains the per-prompt lifetime.
