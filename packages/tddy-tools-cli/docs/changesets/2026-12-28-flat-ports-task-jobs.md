# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The tools CLI injects the session-actions `TasksFactory` at startup and
passes a `TaskRegistryFactory` to the relayed `build` subcommand.
