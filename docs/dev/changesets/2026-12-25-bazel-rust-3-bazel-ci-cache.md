# 2026-12-25 — Bazel for the Rust crates, streak 3 (12/12): the Bazel CI repository cache, written by master, restored by PRs, one entry kept

**Type:** Feature (CI / build infrastructure)

`#bazel-rust-3` 12/12 (PR #1363), on top of the `Bazel` check of 11/12 (#1362). Operator request items 3) and 4),
2026-12-25: publish a build cache with GitHub's facilities, reuse it in PRs, and give it a retention policy so it does not
run the repository out of cache.

**Scope: downloads, not build outputs.** The cache is Bazel's repository cache only. CI keeps no disk cache
(`common:ci --disk_cache=`, from #1362), so every run still compiles every action it selects. As first planned, the
entry also held `--disk_cache`; that was dropped on the rebuilt stack for three measured reasons:
1. Two copies of the outputs do not fit. After the workflow's disk reclaim the runner had 108G free (145G, 37G used),
   and the full selection filled it at action 12,172 of 12,751. The disk cache keeps a second copy of every output, and
   its gc runs only once Bazel is idle.
2. The 4G ceiling is far below a full build's disk-cache working set (this host held 14G for a partial graph), so a
   `master` save of that part would always have been refused.
3. A PR run cannot read a restored disk cache without writing to it: with `--noremote_upload_local_results`, Bazel 9.3.3
   still wrote the same `ac/` and `cas/` entries.
Rejected: a larger runner, which needs operator approval; batching the selection with a clean between batches, which
loses the cache; a disk cache only for small selections, which adds complexity and proves nothing for a full build.

- **Writer**: `bazel.yml` also runs on pushes to `master`, selecting every target. Only that run saves
  (`actions/cache/save@v6`). Pull requests and dispatches restore (`actions/cache/restore@v6`) and never save, so a PR adds
  nothing to the shared 10 GB.
- **Key**: `bazel-v1-<os>-<arch>-<ImageOS>-<hash of MODULE.bazel, .bazelversion, .bazelrc, Cargo.lock>-<run id>`,
  restored by that prefix without the run id, then by `bazel-v1-<os>-<arch>-<ImageOS>-` (the C/C++ toolchain is
  Bazel's, pinned by checksum in `MODULE.bazel` (#1369), so no host compiler version names the key).
- **Content**: `~/.cache/bazel-repository-cache` only; `common:ci --repo_contents_cache=` keeps extracted repositories
  out, and `common:ci --disk_cache=` keeps build outputs out.
- **Trim and ceiling**: a marker is written right after the restore. Before saving, `scripts/bazel-cache.ts prune` deletes
  every repository-cache file older than the marker and refuses the save, with a warning, above `BAZEL_CACHE_MAX_GB` (4)
  counted over the trimmed repository cache.
- **Disk headroom**: the build step prints `df -h /` before the build, and a step after it prints it again, even
  when the build fails.
- **Retention**: a separate `Bazel cache retention` job, the only one holding `actions: write`, runs after a save and
  deletes the older `master` entries of the same prefix plus any `bazel-` entry on another ref (`cachesToDelete`, via
  `gh cache list` / `gh cache delete`). Entries of other families are never touched.
- **Concurrency**: `master` runs are no longer cancelled by the next push, so a busy `master` still saves.

Verified on this host before relying on it: a disk-cache hit bumps the mtime of the `ac/` entry and the output blobs it
reads; only the `cas/` copies of action and command protos stay old, and no hit reads them (skill lesson 83 (a)). A
repository-cache hit bumps the download it reads too, which is what the trim relies on now (measured in a scratch
workspace with a `file://` `http_file`, lesson 83 (b)).

Evidence: `bun test ./scripts/bazel-cache.test.ts ./scripts/bazel-cache-ci.test.ts ./scripts/bazel-ci.test.ts
./scripts/bazel-affected.test.ts` — 110 passed before the scope change (prune on real temporary directories). The
repository-cache-only revision drops the three tests of the removed second directory (`--also`, directory size) and
adds two (prune refuses a second directory; `df` around the build). Its count is the one ci.yml's `CI script tests`
step reports (no bun on the host that made the change).

Operator decision, 2026-12-25: keep `BAZEL_CACHE_MAX_GB=4` and the repository's 10 GB limit. The budget was already over
10 GB on 2026-12-06, so a 4 GB Bazel entry may push the least recently read cargo keys out under LRU — accepted. A remote
cache service was out of scope (external, not approved).
