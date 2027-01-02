# 2027-01-02 — Ports for the project-home tools, the reach and typing

**Type:** Refactor

The values and port traits of the project-home, automation, metrics and LSP-root families are in `api/`, their
names and name rules in `session-tools`, and the engine implements the three new ports of `SessionTools`
(`#flat-t4` 85c). The `ExecToolService` adapter moved to `tddy-daemon-rpc`. See the
[README](../../README.md).
