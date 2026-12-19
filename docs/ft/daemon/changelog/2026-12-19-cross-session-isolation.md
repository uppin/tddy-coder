# 2026-12-19 — Failures in one session or project no longer stop startup cleanup for others

The daemon's startup cleanup of headless conversation directories and of legacy project stack records now logs a warning for an entry it cannot clean and continues with the remaining sessions and projects, instead of aborting on the first error ([#1247](https://github.com/uppin/tddy-coder/pull/1247)). An end-to-end suite proves a daemon restart across several projects, project-home MCP servers and per-session `tddy-tools` wrappers stay isolated from each other and from pointers in a shared repository.

- Updated [Claude Code CLI Session](../claude-cli-session.md).
