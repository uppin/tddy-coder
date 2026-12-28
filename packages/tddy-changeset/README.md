# tddy-changeset

The changeset model and the session metadata stored beside it: `changeset.yaml`, the PR-stack DAG an orchestrator session carries, the unified session directory, and each session's agents, activity and labels.

## Quick Start

```bash
scripts/bazel-run.sh build //packages/tddy-changeset:all
./test -p tddy-changeset
```

## Dependencies

| Crate | Why |
|---|---|
| `tddy-changeset-format` | the record values and their file codecs, its `api/` and `format` parts (see below) |
| `tddy-workflow` | the shared vocabulary |
| `tddy-session-store` | `atomic_file`, `error`, `output` |
| `tddy-graph` | the graph `Context` a stored workflow merges into |

It never depends on `tddy-core`. `packages/tddy-core/tests/core_facade_shape.rs` pins the
dependency order of every crate carved out of `tddy-core` and holds each at or under 10,000
production lines.

## Parts

| Part | Class | Owns |
|---|---|---|
| `api/` | interface (`tddy_changeset_api`) | what a caller needs without the deep behaviour: the changeset and work-queue models, the agent-activity record types, `PendingQuestion`, the participant metadata, the tab-roster types, the session path layout, the `.session.yaml` reads and writes through the filesystem port, and the store itself — the changeset and work-queue reads and writes, the session-directory creators, the work-queue graph decisions (`WorkQueueGraph`) and the lifecycle bootstrap (`SessionLifecycleBootstrap`) (`store`); re-exported here at every old module path |
| `format` | library (`tddy-changeset-format`) | the record values and their file codecs (`changeset.yaml` and its work queue, the work-queue records and their on-disk store, `.session.yaml`'s record, the agent-activity records, the tab roster, the participant metadata), the branch-intent validation, every disk reach through the filesystem port |
| `fixtures` | library for tests (`tddy-changeset-fixtures`) | the sessions layout a PR stack lives in, for the tests of the crates that read or write one, written through the filesystem port over the format records; replaces the removed `test-support` feature |

## Module layout

| Module | Owns |
|---|---|
| `changeset` | `changeset.yaml`: the model and work-queue records from the format library; the merge into a run here — the atomic IO and the on-disk stack are the `api`'s `store` (re-exported at the old paths), and the graph decisions (`WorkQueueGraph`: `topo_order`, `base_ref_for_spawn`) are a trait of the `store`, implemented here over the format library's type |
| `branch_worktree_intent` | new branch from a base, or work on a selected branch; the persisted intent's field validation lives in the format library, re-exported here |
| `session_lifecycle` | the unified session directory's bootstrap (its `SessionLifecycleBootstrap` trait is the `api`'s `store`'s; the production default `UnifiedSessionTreeBootstrap` here); its pure path layout and id validation live in the format library |
| `session_metadata`, `session_agent`, `session_activity`, `session_label`, `session_participant_metadata`, `session_context` | the per-session files beside the changeset; `.session.yaml`'s `harness_resume_token` is the handle a CLI harness printed on exit for resuming its conversation ([architecture](docs/architecture.md#harness-resume-token-session_metadata)) |
| `agent_activity` | the per-session agent tool-call log |
| `elapsed_format`, `source_path` | small helpers |

## Relationship to `tddy-core`

This code lived in `tddy-core`, which re-exports this crate whole (`pub use tddy_changeset::*;`), so
every `tddy_core::…` path it provides still resolves. Write new code against
`tddy_changeset` directly.

## Documentation

- [Architecture](docs/architecture.md)
- [Changesets](docs/changesets/) — applied changeset history
