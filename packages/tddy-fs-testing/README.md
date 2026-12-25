# tddy-fs-testing

Flat-dependency class: `library_for_tests`.

What the tests of a module on the filesystem port need in place of `tddy-fs`:

- `DiskFs` (with `disk_fs()`) — a disk-backed adapter that behaves as `tddy_fs::DiskFs`; `tddy-fs`'s conformance suite runs both.
- `MemFs` (with `mem_fs()`) — the in-memory adapter, re-exported from `tddy-fs-mem`.

And the source guards moved out of `tddy-fs::testing`:

- `direct_disk_io_in` — reports `std::fs`, `tokio::fs`, and bare `fs::` calls under `src/` outside `#[cfg(test)]` items and comments.
- `production_code_in` — yields each non-test, comment-stripped source line under `src/` as a `ProductionLine`.
- `ProductionLine` — relative file path, 1-based line number, and comment-free code text.

The only workspace dependencies are the contract `tddy-fs-contract` and the library `tddy-fs-mem`; `uuid` names the disk adapter's swap files and `tempfile` is dev-only.
