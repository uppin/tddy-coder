# 2026-12-30 — `tddy-tools` reads the tool catalogue from the engine

**Category:** Future enhancement
**Source:** PR #1594 (`#flat-t4` 31), allowlist row `P383`

`tddy-tools` uses the engine's definition builders from about ten modules, four name checks and
`StartSessionArgs` with its schema, and `project_home_tool_defs` alone gathers definitions from over
twenty engine modules. Cutting the edge moves the whole tool catalogue, which is generated schema and
not api material, so it was left out of the api change.

The work: a part of `tddy-tool-engine` that holds the definitions, their names and the `StartSession`
arguments, which `tddy-tools` depends on. It also shrinks an engine that is over the size limit.
