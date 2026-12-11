# 2026-12-11 — Master runs only the e2e legs in release

**Type:** Fix

A master run took hours, largely because each of the three unit-test shards
recompiled the shared dependency graph in optimized release, uncached, on its
own runner. The release binaries are already exercised by the e2e legs and the
web shards' backend, which stay in release.

## What changed

- `Rust tests` shards (`rust-test-shard`) now always build **debug**
  (`PROFILE: debug`), on master too. They restore — and on master write — the
  same `test-shard-<i>` cargo caches a PR uses, and install the `Rust build`
  fixture binaries into `target/debug`.
- The `Cache feed (test shard i/3)` jobs are gone: their only job was writing
  those keys on release runs, which the shards now do themselves. The
  `Cache feed (build)` / `(build arm64)` jobs stay for the `build` keys.
- `scripts/master-release-ci.test.ts` pins the exception (unit shards are
  debug-only and cache unconditionally), and `docs/dev/guides/ci.md`
  describes it. The e2e archive/shards, the LiveKit leg, the web shards, the
  shipped release set and both snapshot packaging/desktop legs are unchanged.
