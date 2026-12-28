# 2026-12-27 — tddy-actions gets an api of its action and tool vocabulary

**Type:** Refactor · PR [#1460](https://github.com/uppin/tddy-coder/pull/1460) (`#flat-api` 5/9)

`#flat-api` tranche 2, node 5: `tddy-actions` gets an `:api` of its action and tool vocabulary and
its `ToolHost` port, its test host builder becomes a library for tests, and the five callers that
needed only those stop depending on the implementation. No behaviour change. The allowlist rows
cut are `T58`, `T66`, `P502`, `P460`, `P526`; row counts live in
[`tools/flat-dependencies/allowlist.json`](../../../tools/flat-dependencies/allowlist.json), not in docs.

- `packages/tddy-actions/api` — the interface (`tddy_actions_api`, re-exported by the crate): the
  `spec` types (with `ActionSpec::validate`), `ActionError`, `ActionCatalog`,
  `SessionManifestFields` / `BuildActionFields` with their `into_spec` conversions, and the `tool`
  vocabulary (`ToolDef::parse`, `ToolError`, `RunSection` with `render_argv`, `TemplateParams`,
  `NetworkSection`, `HostPattern::parse`, `ResolvedTool`, `ExtensionOwner`). What runs stays out:
  the `ToolRegistry`, the process host, the runtimes and the disk loader, and the built-in tool
  YAML, stay in the implementation (`tddy_rust_api` has no `compile_data`). The interface's own
  unit tests run through a hand-declared `api-unit` `rust_test`, since `tddy_rust_api` declares no
  unit target for an `:api`.
- `packages/tddy-actions/contract` — a new contract part (`tddy-actions-contract`): the `ToolHost`
  port and the `TargetBinary` value its `target_output` question names. It sits beside the `:api`
  rather than inside it because a library for tests may not depend on an interface (the guard's
  rule) while `tddy-actions-testing` implements the port; the `:api` re-exports it, so
  `tddy_actions::tool::ToolHost` keeps resolving for the callers that stay.
- `packages/tddy-actions/testing` — a new library for tests (`tddy-actions-testing`, `testonly`):
  the one `a_tool_host` / `AToolHost` fixture builder, over the `Fs` port the test names, instead
  of `ProcessToolHost`. The `testing` feature and its `#[cfg(feature)]` module are gone from
  `tddy-actions`; `tddy-agent-launch`, `tddy-daemon` and `tddy-room-testkit` (whose rows stay) now
  import `tddy_actions_testing::…`.
- The five callers whose tests needed nothing more depend on the interface, the contract or the
  testing library instead of the implementation: `tddy-coding-subagent`, `tddy-telegram-control`,
  `tddy-sandbox-recipes`, `tddy-daemon-rpc`, `tddy-session-lifecycle`. Kept for tranche 3:
  `P446` (a loader port for the built-in YAML), `P426` / `P441` / `P417` (an injected `ToolHost`),
  `P428` / `P464` / `P537` (an `ActionRunner` port that needs `tddy-task` values and a registry
  port). `ToolRegistry` stays in the implementation; its in-memory half moves when the loader port
  exists.

Cross-package entry for the crate itself:
[`packages/tddy-actions/docs/changesets/2026-12-27-actions-api-tool-vocabulary.md`](../../../packages/tddy-actions/docs/changesets/2026-12-27-actions-api-tool-vocabulary.md).
