# `move_item` with `reexport: none` names a crate its callers do not declare

**Status:** Open
**Recorded:** 2027-01-01, `#flat-t4` 68. Related:
[edits other packages' callers](2026-10-08-restructure-move-item-reexport-none-edits-other-packages-callers.md).

`reexport: none` re-points every caller, those in other packages included, to the crate that defines the item. Where a caller reaches it through a
third crate's facade, its package may not declare the defining crate. `check --deep` reported `no findings`, all four moves were applied,
and the build then failed with `E0433`.

```json
{"op":"move_item","anchor":{"kind":"items","file":"packages/tddy-changeset/src/changeset/merge.rs",
  "items":["tddy_changeset::changeset::merge::resolve_model"]},
 "name":"goal_model","to":"tddy_changeset::changeset","reexport":"none"}
```

```rust
// packages/tddy-workflow-recipes/src/tdd/hooks/before.rs; its Cargo.toml declares tddy-core, not tddy-changeset
use tddy_core::changeset::{read_changeset_on, resolve_model, update_state}; // before
use tddy_changeset::changeset::goal_model::resolve_model;                   // written for resolve_model: E0433
```

`reexport: outside` avoids it: the facade stays and no other package is edited.

To fix: keep the caller's path where its package does not declare the defining crate, as `repoint_facade_imports` does, or refuse it in
`check --deep`.
