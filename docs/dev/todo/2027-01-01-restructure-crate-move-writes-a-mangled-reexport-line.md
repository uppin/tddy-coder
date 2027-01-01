# `move_module_to_crate` wrote a broken re-export line

**Status:** Open
**Recorded:** 2027-01-01, PR #1694 (`#flat-t4` 68).

Moving the `source_path` module from `tddy-changeset` into `tddy-workflow-recipes`, the facade written into
`packages/tddy-changeset/src/lib.rs` was not Rust:

```rust
pub use tddy_workflow_recipes::source_path::{classify_rust_source_path, RustSourcePathKind};h, RustSourcePathKind};
```

The tail of the replaced line survived after the new text. The apply reported success. The line was removed by hand
(the facade was dropped in a later commit of the same PR).
