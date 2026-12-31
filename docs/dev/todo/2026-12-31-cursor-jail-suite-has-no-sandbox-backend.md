# 2026-12-31 — The macOS Cursor jail suite starts a real jail with no sandbox backend

**Category:** Known failing test
**Source:** planning of PR #1623 (`#flat-t4` 47)

The macOS module of `packages/tddy-session-lifecycle/tests/cursor_cli_from_spec_acceptance.rs`
(`mod jailed`) starts a real jail, but installs neither a sandbox backend nor a host relay. Its tests
should fail with `NoSandboxBackend`. No CI job builds that module on macOS, so this was found by
reading and has not been run.

The suite belongs in `packages/tddy-session-lifecycle/whole/jail-tests`, where a part may name the
backend and the relay; `tddy-session-lifecycle` itself may name neither.

Deferred because #1623 is a dependency cut that changes no behaviour, and fixing this moves a suite
that cannot be run without a macOS host.
