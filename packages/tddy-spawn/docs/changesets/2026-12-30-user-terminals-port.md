# 2026-12-30 — Terminals as another OS user behind an interface

**Type:** Refactor

`tddy-spawn/api` holds the `UserTerminals` port, which `SupervisorTerminals` implements, and
`UserProcesses` gains `run_output_as_user`.

[Cross-package entry](../../../../docs/dev/changesets/2026-12-30-flat-t4-cli-sessions-spawn.md).
