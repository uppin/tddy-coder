# 2026-12-31 — `master` saves Bazel's downloads again, and only when they changed

**Type:** Fix

- **The job `Bazel cache` runs again** on every push to `master`, with its retention. Since 2026-12-27 every Bazel job
  restored the entry of that day and downloaded what had been added since.
- **It saves only when a download changed.** Its marker lists the files that were restored, and
  `scripts/bazel-cache.ts prune` answers `save=false` when the trimmed cache holds the same ones. Half of the pushes
  change the key's hash, mostly through the workspace's own lines in `Cargo.lock`, and need no new download.
- **The trim keeps a download whole.** Bazel marks where a download came from in an empty file beside it, does not touch
  that file when it uses the download, and downloads again when it is missing. The trim deleted those files, so every
  entry it saved was one whose downloads Bazel repeated.
- **x86_64 only.** The arm64 downloads are 2.7 GB compressed, most of it LLVM's own archive, of the repository's 10 GB.
- **No job is switched off any more.** The input `disabled_checks` is gone from `bazel.yml`, and with it
  `scripts/switched-off-checks.test.ts`. Its one test that still says something, that the CI script tests run for every
  change, is in `scripts/ci-web-only-ci.test.ts`.
