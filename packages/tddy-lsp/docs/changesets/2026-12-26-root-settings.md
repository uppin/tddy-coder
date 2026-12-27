# 2026-12-26 — A launch can make its settings per workspace root

**Type:** Feature

`LaunchSpec::with_root_settings` makes `initializationOptions` from a command run in the root when a server
starts there. `LspClient::describe_root_again` gives a running server new ones, and
`LspRegistry::release` drops a server so the next caller starts a fresh one.

Reference: [workspace-root.md](../workspace-root.md#settings-that-depend-on-the-root).
