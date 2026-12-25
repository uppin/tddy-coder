# tddy-fs-testing

Flat-dependency class: `library_for_tests`.

Test-only source guards moved out of `tddy-fs::testing` so crates checking their own production code can depend on them without pulling in `tddy-fs`:

- `direct_disk_io_in` — reports `std::fs`, `tokio::fs`, and bare `fs::` calls under `src/` outside `#[cfg(test)]` items and comments.
- `production_code_in` — yields each non-test, comment-stripped source line under `src/` as a `ProductionLine`.
- `ProductionLine` — relative file path, 1-based line number, and comment-free code text.

Zero workspace dependencies and zero runtime dependencies (`tempfile` is dev-only).
