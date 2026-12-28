# 2026-12-28 — A newer commit on `master` takes over from the one being tested

**Type:** CI

- **Now** a push to `master` no longer waits until the commit before it is tested. Its run compiles after the older one's compile job, and each of its test and lint shards cancels the older run's same shard and starts from the results that one saved.
- The older run ends as cancelled, not red. The newer one covers its changes, because `master` is tested from the last commit whose own run passed.
- So a red run on `master` can be about several commits. The summary of the red check links the range and lists them.
- Pinned by `scripts/superseded-master-ci.test.ts`.
