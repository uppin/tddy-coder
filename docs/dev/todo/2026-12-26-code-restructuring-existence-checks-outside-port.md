# The restructuring engine asks the disk, not the port, whether a path exists

**Found:** 2026-12-26, wrapping `#1378` (`#flat-deps` 8/15). Predates it.

`tddy-code-restructuring` takes its filesystem port from the caller, and several questions of existence still use
`std::path::Path`'s `is_file` / `exists`: `item_anchor.rs` (`item_anchor_at`), `plan_store/live.rs`
(`rewritten_hint`), `plan/codec/headerless.rs`, `runner/rehearsal.rs`, `backends/rust/item_move/outside.rs` and
`crate_move/`. Every production port is `DiskFs`, so the answers agree; an in-memory port would not be consulted.

**What would close it:** route each through the port (`Fs::metadata_follow` for `is_file`; `Fs::exists` does not follow
a final symlink, so check that per site). `item_anchor_at` is public and needs the port as a parameter.
