# 2026-12-28 — The snapshot is published again

**Type:** CI

- **Before**, the snapshot's web bundle, packages and desktop bundles were built and published only in a manual release run: each desktop job compiled the desktop app from nothing for an hour.
- **Now** the `Release build` job builds the desktop app beside the release binaries, with the same command and cache, and uploads it; the desktop jobs download it and only wrap it. The packaging and desktop jobs run on every release run — on every push to `master` — and `snapshot.yml` publishes the snapshot again (the `false` in its condition is gone).
