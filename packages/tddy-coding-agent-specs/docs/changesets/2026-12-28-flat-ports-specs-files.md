# 2026-12-28 — The embedded spec files and tool-name lists moved into a `files` library

**Type:** Refactor

`#flat-ports 7/16` ([#1477](https://github.com/uppin/tddy-coder/pull/1477)).

- Added the nested library part `files/` (crate `tddy-coding-agent-specs-files`, flat-dependency
  class `library`): every `specs/*.yaml` as an `include_str!` constant (`*_SPEC_YAML`),
  `AGENT_ENV_BASE_YAML` and `AGENT_ENV_BASE_EMBEDDED_PATH`, the `specs` filegroup other crates'
  tests read, and `claude_tools::workspace_exec_tool_names`. Text only — no I/O, no dependencies.
  The spec files moved whole from `specs/` to `files/specs/`.
- The spec crate re-exports every constant and `workspace_exec_tool_names`, so its own callers'
  paths are unchanged.
- Switched the test-only callers from the deep spec crate to the part: `tddy-daemon-sandbox`
  (`tool_catalog_sync`) and `tddy-tools` (`dynamic_tool_router_wiring_acceptance`) take
  `workspace_exec_tool_names` from the part; the "names no coding agent" tests of
  `tddy-supervisor`, `tddy-session-lifecycle` and `tddy-e2e/install-config` and `tddy-usage`'s
  binding tests read the part's `specs` filegroup.

See [coding-agent-specs.md](../coding-agent-specs.md) and the
[cross-package entry](../../../../docs/dev/changesets/2026-12-28-flat-ports-specs-files.md).
