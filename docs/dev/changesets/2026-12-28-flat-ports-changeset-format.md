# 2026-12-28 — Flat ports: the changeset crate's `:api`, format library and fixtures (`#flat-ports` 5/16)

**Type:** Architecture Change

`#flat-ports` node p5. Gives `tddy-changeset` an `:api`, a format library and a fixtures library
for tests, and cuts the allowlist rows whose edges reached it for only those — behaviour
unchanged, no new row, the guard green.

## What changed

- `packages/tddy-changeset/api` — new `:api` (`tddy_changeset_api`): the changeset and
  work-queue models, the agent-activity record types, `activity_notice`, `PendingQuestion`,
  the participant metadata, the tab-roster types, the session path layout, and the
  `.session.yaml` reads and writes through the filesystem port (reporting the store interface's
  `WorkflowError`).
- `packages/tddy-changeset/format` — new library part (`tddy-changeset-format`): the record
  values and their file codecs, every disk reach through the filesystem port. Holds the
  work-queue store's I/O as the one guide-row deviation (the fixtures part may depend on
  libraries only; named in `tools/flat-dependencies/crates.json`).
- `packages/tddy-changeset/fixtures` — new library for tests (`tddy-changeset-fixtures`): the
  sessions layout a PR stack lives in, written through the filesystem port over the format
  records. The `test-support` feature is gone from `tddy-changeset`'s manifest; every crate that
  turned it on dev-depends on the fixtures crate.
- `WorkQueue::topo_order` and `base_ref_for_spawn` become the implementation's `WorkQueueGraph`
  trait (they return the store interface's `WorkflowError`, which the format library may not
  name); `display_order` (pure) stays a method. `merge_participant_metadata_json` moves to the
  format library; the graph merge stays in the implementation.
- The eight callers that needed only those surfaces moved onto the parts: T1, T8, T30, T43, T49,
  T50, P203, P245 — `tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-session-lifecycle`,
  `tddy-tool-engine`, `tddy-work-queue`, `tddy-workflow-recipes` (through tests),
  `tddy-livekit` and `tddy-session-activity` — production and tests both. The rows are deleted
  from `tools/flat-dependencies/allowlist.json` and their `MAY_STAY` lines from
  `tools/flat-dependencies/guard_test.py`; `crates.json` gains rows for the two new parts.
- Callers that used the fixtures feature (`tddy-session-worktree`, `tddy-workflow-engine`,
  `tddy-integration-tests`, `tddy-core`'s shape test) switched their dev-deps to
  `tddy-changeset-fixtures`; their own allowlist rows (P340, P398) stay.

## Decisions

- The record values, their codecs and the on-disk work-queue store live in the `format` library,
  and the `:api` re-exports them: with the api holding only the models and format the no-I/O
  codecs, the guard cannot pass — the fixtures part is a library for tests and may depend on
  libraries and contracts only, never the interface, while every fixture takes `Changeset`,
  `WorkQueue`, `SessionMetadata` or the work-queue store. The api keeps the guide's interface
  surface — the `.session.yaml` port I/O that reports the store interface's `WorkflowError`.
- The fixtures' layout writes go through the port directly, with identical bytes for the same
  inputs; the error mapping the implementation's wrappers do is dropped inside fixtures (they
  `.expect()`); test assertions unchanged.
- `repo_root_for_session` stays in the implementation (it reads `changeset.yaml` through the
  implementation's `read_changeset_on`); the other five `.session.yaml` I/O functions moved to
  the `:api` as the record's codec half.
