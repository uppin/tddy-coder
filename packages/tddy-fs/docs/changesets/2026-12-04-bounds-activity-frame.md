# 2026-12-04 — `Fs::read_from` and the `mem.rs` decomposition

**Type:** Bug Fix

`Fs::read_from(path, offset)` returns bytes from an offset: the default slices a whole read, `DiskFs` seeks, `MemFs` slices and counts only sliced bytes in `bytes_read`. Unit tests cover offset 0, mid-file and past-the-end per adapter. Detail: [filesystem-port.md](../filesystem-port.md).

`mem.rs` decomposes with the node tree (`Node`, `Tree`, path helpers) in `mem/tree.rs`: `mem.rs` 789 → 464 production lines, `tree.rs` 348. The `oversized-file-mem` code issue is closed.

Scoped tests: 45 suites green across `tddy-daemon-livekit`, `tddy-fs` and `tddy-changeset`; clippy and `cargo fmt --check` clean.

Cross-package entry: [2026-12-04-bounds-activity-frame.md](../../../../docs/dev/changesets/2026-12-04-bounds-activity-frame.md).
