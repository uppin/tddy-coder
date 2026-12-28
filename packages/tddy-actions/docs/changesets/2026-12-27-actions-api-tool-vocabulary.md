# 2026-12-27 — This crate's vocabulary moves to `api/`, its port to a contract part

**Type:** Refactor · PR [#1460](https://github.com/uppin/tddy-coder/pull/1460) (`#flat-api` 5/9)

The action and tool vocabulary this crate names — the `spec` types, `ActionError`,
`ActionCatalog`, the session-manifest and build-action fields, and the `tool` module's
definitions, errors, sections and argv rendering — is now the interface built from the `api/`
directory beside this crate (`tddy_actions_api`), and the `ToolHost` port is the new contract part
`tddy-actions-contract`. The crate re-exports both, so a caller keeps one path
(`tddy_actions::ActionSpec`, `tddy_actions::tool::ToolHost`). What runs stays here: the
`ToolRegistry`, `ProcessToolHost`, the runtimes and the disk loader, and the built-in tool YAML.
The test host builder (`a_tool_host`, `AToolHost`) left the `testing` feature for the `testonly`
library [`tddy-actions-testing`](../../testing/README.md), which implements the contract port.
Cross-package entry:
[`docs/dev/changesets/2026-12-27-flat-api-actions-api.md`](../../../../docs/dev/changesets/2026-12-27-flat-api-actions-api.md).
