# tddy-log

The tddy log sink: config-driven loggers and policies, multi-output routing, startup rotation, and the guards that keep log output off a stdio a TUI or an RPC relay owns.

## Quick Start

```bash
scripts/bazel-run.sh build //packages/tddy-log:all
./test -p tddy-log
```

## Dependencies

No deep dependency: the contract `tddy-fs-contract` and the value library `tddy-log-config`.

It never depends on `tddy-core`. `packages/tddy-core/tests/core_facade_shape.rs` pins the
dependency order of every crate carved out of `tddy-core` and holds each at or under 10,000
production lines.

## Module layout

| Module | Owns |
|---|---|
| `config` ([`tddy-log-config`](../config/README.md)) | `LogConfig` (loggers, policies, selectors) as a value library — the sink re-exports it at the old path |
| `log_backend` | `TddyLogger`, `init_tddy_logger`, rotation, the TUI log buffer |
| `api` | the `SessionLogs` port, which points the process's log output into a session directory |
| `process_log` | `ProcessLog`, that port over the process's logger |
| `stdio_safety` | `enforce_stdio_safe_log_output`, `redirect_fd_to_file` for `--stdio` processes |

## Relationship to `tddy-core`

This code lived in `tddy-core`, which re-exports this crate whole (`pub use tddy_log::*;`), so
every `tddy_core::…` path it provides still resolves. Write new code against
`tddy_log` directly.

## Documentation

- [Architecture](docs/architecture.md)
- [Changesets](docs/changesets/) — applied changeset history
- [Code issues](docs/code-issues/) — open analyzer and structural findings
