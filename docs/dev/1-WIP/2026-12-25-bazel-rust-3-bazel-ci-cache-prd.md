# PRD: Bazel CI cache — published from master, reused by PRs, with a retention policy

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Stack**: `#bazel-rust-3` 12/12 · **Branch**: `feature/bazel-rust-3/bazel-ci-cache`
**Changeset**: [2026-12-25-bazel-rust-3-bazel-ci-cache.md](./2026-12-25-bazel-rust-3-bazel-ci-cache.md)

## Operator request

Items **3)** and **4)** of the operator's 2026-12-25 request (items 1 and 2 are 11/12,
[#1362](https://github.com/uppin/tddy-coder/pull/1362)): "ideally, we should use github facilities to publish build cache
and re-use it in PRS" and "github-based cache should have some retention policy not to run out of it".

## Problem

After 11/12 every `Bazel` run starts cold: it downloads every crate and toolchain and compiles everything the
selection reaches from scratch. The repository's Actions cache is 10 GB, shared with the nix store and the cargo keys,
and was already over budget on 2026-12-06 (`ci.md` § Caching and the 10 GB budget). A Bazel cache that PRs could write
would evict `master`'s cargo and Bazel entries; one that nobody trims would grow until GitHub's LRU eviction removes
whatever was used least recently.

## Behaviour

1. **Only `master` writes.** `bazel.yml` gains `push: branches: [master]`. A push builds and tests **every** target
   (`--all`), so the cache it saves covers the whole workspace. Pull requests and dispatches **restore only**
   (`actions/cache/restore`); nothing a PR does can add an entry.
2. **What is cached**: Bazel's `--disk_cache` (action outputs and test results) and the download half of
   `--repository_cache` (crate archives, the Rust toolchain, the macOS libwebrtc archive). The repo *contents* cache
   (extracted repositories) is turned off under `--config=ci`, so the entry holds only what cannot be recomputed
   cheaply.
3. **Key scheme**: `bazel-v1-<os>-<arch>-xcode<version>-<inputs>-<run id>`, where `<inputs>` hashes `MODULE.bazel`,
   `.bazelversion`, `.bazelrc` and `Cargo.lock`. Restore tries the same `<inputs>` first, then any entry of the same
   os/arch/Xcode (the caches are content-addressed, so an older entry is a partial hit, never a wrong one). The Xcode
   version is in the key because a toolchain change invalidates compiled C objects (`bazel.md`: "after a host
   toolchain upgrade, delete the disk cache").
4. **Trim to this run's working set before saving.** A marker file is written before the build; after it,
   `scripts/bazel-cache.ts prune` deletes every disk-cache entry this run did not read or write (mtime older than the
   marker), so a saved entry never carries actions the current tree no longer produces.
5. **Size ceiling.** If the trimmed cache is still above `BAZEL_CACHE_MAX_GB` (default **4**), the save is skipped
   with a warning naming the size: an oversized entry would evict the cargo keys.
6. **Retention.** After a successful save, a separate job with `actions: write` — the only job that holds it, and only
   on a `master` push — runs `scripts/bazel-cache.ts retention`: it lists the repository's `bazel-` entries and deletes
   every `master` entry of the same os/arch prefix except the newest, plus any `bazel-` entry on a ref other than
   `master` (none should exist). Entries of other prefixes (nix, cargo, webrtc) are never touched.
7. **Steady state**: one `bazel-` entry per os/arch (today: one, macOS arm64), at most `BAZEL_CACHE_MAX_GB`. GitHub's
   own rules still apply: an entry unread for 7 days is removed (a quiet `master` cools the cache; the next push
   rebuilds it), and past the repository limit GitHub evicts by last access.

## Acceptance criteria

- **AC1** — the retention decision is a pure function over the cache listing: newest `master` entry per prefix kept;
  older `master` entries and non-`master` `bazel-` entries deleted; non-`bazel-` entries never selected.
- **AC2** — the prune decision is pure over (path, mtime) entries and a marker time; the prune command deletes exactly
  those files in a real directory and reports bytes kept.
- **AC3** — the size verdict refuses a save above the ceiling and names both numbers.
- **AC4** — `bazel.yml` pinned as data: `push` to `master` added; restore via `actions/cache/restore` with the
  `bazel-v1-` key and two restore prefixes; save via `actions/cache/save` only on a `master` push and after the prune
  and size check; the main job holds no `actions: write`; the retention job alone holds it, needs the main job, and runs
  only on a `master` push after a save; a push selects `--all`.
- **AC5** — `.bazelrc`'s `ci` config turns the repo contents cache off.
- **AC6** — `ci.md` § Caching and the 10 GB budget lists the `bazel-` entry, its writer, its ceiling and its retention;
  `bazel.md` § CI describes the cache.
- **AC7** — on CI: the PR's own run restores nothing (no `master` entry yet) and still passes; after merge, the first
  `master` run saves one entry and the retention job deletes none. Verified after merge, reported, not gated.

## Out of scope

- A remote cache service (BuildBuddy, a self-hosted bazel-remote, …) — an external dependency the operator has not
  approved.
- PR-scoped cache entries (a PR reusing its own previous run).
- Raising the repository cache limit — an admin and billing decision; see the open question in the changeset.
- Linux caches.
