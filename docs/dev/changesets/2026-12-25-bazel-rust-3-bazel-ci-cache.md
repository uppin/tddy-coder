# 2026-12-25 — Bazel for the Rust crates, streak 3 (12/12): the Bazel CI cache, written by master, restored by PRs, one entry kept

**Type:** Feature (CI / build infrastructure)

`#bazel-rust-3` 12/12 (PR #1363), on top of the `Bazel` check of 11/12 (#1362). Operator request items 3) and 4),
2026-12-25: publish a build cache with GitHub's facilities, reuse it in PRs, and give it a retention policy so it does not
run the repository out of cache.

- **Writer**: `bazel.yml` also runs on pushes to `master`, selecting every target. Only that run saves
  (`actions/cache/save@v6`). Pull requests and dispatches restore (`actions/cache/restore@v6`) and never save, so a PR adds
  nothing to the shared 10 GB.
- **Key**: `bazel-v1-<os>-<arch>-xcode<version>-<hash of MODULE.bazel, .bazelversion, .bazelrc, Cargo.lock>-<run id>`,
  restored by that prefix without the run id, then by `bazel-v1-<os>-<arch>-xcode<version>-`.
- **Content**: `~/.cache/bazel-disk-cache` and `~/.cache/bazel-repository-cache`; `common:ci --repo_contents_cache=` keeps
  extracted repositories out.
- **Trim and ceiling**: a marker is written right after the restore. Before saving, `scripts/bazel-cache.ts prune` deletes
  every disk-cache file older than the marker and refuses the save, with a warning, above `BAZEL_CACHE_MAX_GB` (4) counted
  over the trimmed disk cache plus the repository cache.
- **Retention**: a separate `Bazel cache retention` job, the only one holding `actions: write`, runs after a save and
  deletes the older `master` entries of the same prefix plus any `bazel-` entry on another ref (`cachesToDelete`, via
  `gh cache list` / `gh cache delete`). Entries of other families are never touched.
- **Concurrency**: `master` runs are no longer cancelled by the next push, so a busy `master` still saves.

Verified on this host before relying on it: a disk-cache hit bumps the mtime of the `ac/` entry and the output blobs it
reads; only the `cas/` copies of action and command protos stay old, and no hit reads them (skill lesson 68).

Evidence: `bun test ./scripts/bazel-cache.test.ts ./scripts/bazel-cache-ci.test.ts ./scripts/bazel-ci.test.ts
./scripts/bazel-affected.test.ts` — 100 pass (prune and directory size on real temporary directories).

Open at wrap time, for the operator: the repository's cache budget was already over 10 GB on 2026-12-06, so even one 4 GB
entry pushes the least recently read cargo keys out. Raising the repository's cache limit (admin setting, billed beyond
10 GB) or lowering the ceiling is their call. A remote cache service was out of scope (external, not approved).
