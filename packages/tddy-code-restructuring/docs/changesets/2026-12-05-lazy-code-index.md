# 2026-12-05 — A run reaches rust-analyzer only for a plan naming a Rust file

**Type:** Fix

`runner::names_a_built_in_file(plan)` and `registry_for_waiting_on` (the built-in server optional) let a
host start rust-analyzer only when a plan names a `.rs` file.

Cross-package record: `docs/dev/changesets/2026-12-05-lazy-code-index.md`.
