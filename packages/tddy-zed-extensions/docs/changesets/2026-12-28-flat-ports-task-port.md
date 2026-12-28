# 2026-12-28 — The language-server suite over the Tasks port

**Type:** Refactor

The language-server suite's `LspRegistry` runs on the `MemTasks` fake of the `Tasks` port
(`tddy-task-contract`) instead of a concrete `TaskRegistry`. (#1471, `#flat-ports` 1/16)
