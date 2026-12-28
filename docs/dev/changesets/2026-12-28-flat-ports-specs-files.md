# 2026-12-28 — The coding-agent spec files and tool-name lists moved into a `files` library

**Type:** Refactor

`#flat-ports 7/16` ([#1477](https://github.com/uppin/tddy-coder/pull/1477)).

- **Before**, four deep modules kept test-only edges to `tddy-coding-agent-specs`
  (`tddy-daemon-sandbox`, `tddy-supervisor`, `tddy-tools`, `tddy-usage`): their tests read the
  crate's embedded spec YAML or `workspace_exec_tool_names`, which forced the whole spec crate —
  its codec pulls `tddy-actions`, `tddy-agent-backend` and `tddy-usage` — into every one of their
  test graphs.
- **Now** those pieces live in the nested library part `files/` (crate
  `tddy-coding-agent-specs-files`, flat-dependency class `library`): the embedded `specs/*.yaml`
  constants, `AGENT_ENV_BASE_YAML` with its reported path, the `specs` filegroup other crates'
  tests read, and `claude_tools::workspace_exec_tool_names`. Text only — no I/O, no dependencies.
  The spec crate re-exports everything, so its own callers are unchanged; the four callers' tests
  and the "names no coding agent" tests (`tddy-supervisor`, `tddy-session-lifecycle`,
  `tddy-e2e/install-config`) depend on the part instead.
- The allowlist rows of those four edges are deleted (named by id in
  [the flat-dependencies guide](../guides/flat-dependencies.md)); `guard_test` passes without
  them.

See [coding-agent-specs.md](../../packages/tddy-coding-agent-specs/docs/coding-agent-specs.md).
