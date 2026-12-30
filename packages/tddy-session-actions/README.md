# tddy-session-actions

Session actions run against one session: listing and invoking them from a session directory, the background jobs that run them, and the pipeline that validates and chains their results. Holds the engine of the declarative action store, over the values and ports of `tddy-session-store`'s `:api`, and reads a session's `changeset.yaml` through the changeset store's `:api`.

## Quick Start

```bash
scripts/bazel-run.sh build //packages/tddy-session-actions:all
./test -p tddy-session-actions
```

## Dependencies

| Crate | Why |
|---|---|
| the changeset store's `:api` | `read_changeset_on`, for the session's repo root |
| `tddy-session-store`'s `:api` | the action values, the ports the engine implements, `WorkflowError` |
| `tddy-actions`' `:api` | the action runtime port every manifest runs on |
| `tddy-task`'s `:api` | the task ports, and `TaskStatus`, the lifecycle value a job reports |

It never depends on `tddy-core`. `packages/tddy-core/tests/core_facade_shape.rs` pins the
dependency order of every crate carved out of `tddy-core` and holds each at or under 10,000
production lines.

## Module layout

| Module | Owns |
|---|---|
| `session_actions` | the engine (parsing, validation, discovery, invocation, `FsSessionActionEngine`) and `session_dir` (`list_actions_in_session_dir`, `invoke_action_in_session_dir_on`) |
| `session_action_jobs` | non-blocking runs keyed by `job_id`: invoke, wait, stop |
| `session_action_pipeline` | env merge, input mappers, output transforms validated with `jsonschema` |

## Relationship to `tddy-core`

This code lived in `tddy-core`, which re-exports this crate whole (`pub use tddy_session_actions::*;`), so
every `tddy_core::…` path it provides still resolves. Write new code against
`tddy_session_actions` directly.

## Documentation

- [Architecture](docs/architecture.md)
- [Changesets](docs/changesets/) — applied changeset history
- [Code issues](docs/code-issues/) — open analyzer and structural findings
