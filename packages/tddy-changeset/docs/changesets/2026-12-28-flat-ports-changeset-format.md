# 2026-12-28 — The changeset crate gains an `:api`, a format library and fixtures (`#flat-ports` 5/16)

**Type:** Architecture Change

- New `api/` interface (`tddy_changeset_api`): the changeset and work-queue models, the
  agent-activity record types, `activity_notice`, `PendingQuestion`, the participant metadata,
  the tab-roster types, the session path layout, and the `.session.yaml` reads and writes
  through the filesystem port (reporting the store interface's `WorkflowError`). Re-exported at
  every old module path, so no caller path changed.
- New `format` library part (`tddy-changeset-format`): the record values and their file codecs —
  `changeset.yaml`'s model and work queue, the work-queue records and their on-disk store,
  `.session.yaml`'s record, the agent-activity records, the tab roster, the pending question and
  the participant metadata — every disk reach through the filesystem port. The one guide-row
  deviation is the store's I/O in a `library`: the fixtures part may depend on libraries only, so
  the on-disk stores its fixtures lay out live here (named in `tools/flat-dependencies/crates.json`).
- New `fixtures` library-for-tests part (`tddy-changeset-fixtures`): the sessions layout a PR
  stack lives in (`a_stack_host`, `a_stack_session_dir`, `write_changeset_with_stack`,
  `stack_on_disk`), written through the filesystem port over the format records. The
  `test-support` feature is gone from this crate's manifest; every crate that turned it on
  dev-depends on the fixtures crate instead.
- The work-queue graph decisions (`topo_order`, `base_ref_for_spawn`) become the
  implementation's `WorkQueueGraph` trait — they return the store interface's `WorkflowError`,
  which the format library may not name, and a library type's inherent methods are only its own
  crate's. `display_order` (pure) stays a method. Callers name the trait once.
- `merge_participant_metadata_json` moves to the format library; the graph merge
  (`merge_persisted_workflow_into_context`) stays in the implementation.
