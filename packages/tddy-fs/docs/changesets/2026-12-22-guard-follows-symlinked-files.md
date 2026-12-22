# 2026-12-22 — The direct-disk-io guard scans symlinked source files

**Type:** Bug Fix

`tddy_fs::testing::production_code_in` (behind `direct_disk_io_in`, the `tests/fs_port.rs` guard of every migrated crate) counts a symlink to a `.rs` file as a file. Bazel lays a test's data out as symlinks to the sources, and the walk used `DirEntry::file_type`, which does not follow them: under Bazel every guard scanned no file and passed. A symlinked directory is still not followed, so a link can neither loop the walk nor bring a tree in twice. Covered by `a_symlinked_source_file_is_scanned_like_the_file_it_names` in `tests/direct_disk_io.rs`. Detail: [filesystem-port.md](../filesystem-port.md).

Scoped: `./test -p tddy-fs` green, `cargo clippy -p tddy-fs --all-targets -- -D warnings` clean.

Cross-package entry: [2026-12-22-bazel-rust-bootstrap.md](../../../../docs/dev/changesets/2026-12-22-bazel-rust-bootstrap.md).
