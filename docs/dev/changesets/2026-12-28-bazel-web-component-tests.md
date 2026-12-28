# 2026-12-28 — Bazel runs the Cypress component specs

**Type:** Feature

- `tddy_component_tests` (`bazel/web.bzl`) declares a package's component specs as Bazel tests, `component-<n>`, up to
  ten specs in one Cypress process. Twelve packages have 50 of them, with 426 specs and 2,436 tests. The specs of
  `tddy-livekit-rpc-web` start Rust programs and stay in `web.yml`.
- `aspect_rules_cypress` 0.8.0 brings Cypress 14.5.4, the version of the lock, pinned by a checksum for each platform.
- `bazel/web-component-driver.mjs` runs a group: a home, a cache, a port and a display of its own, no retries, one JUnit file.
  A spec that did not run or held no test is a failure.
- `bazel-web.yml` runs the groups in the jobs `Web test shard 1 of 4` to `4 of 4`. A plan job starts only the shards that
  hold a group of an affected package. Each shard starts from the results of `master` and its own earlier ones, and keeps
  what it has when a test fails. The three shards of `web.yml` are gone; one job there runs the two suites that need Rust.
- The workflow may hold ten jobs at a time (`scripts/bazel-web.test.ts`), six before.
- Two specs of `AuthGithubCredentialPollingAcceptance` moved the clock or sent the focus event before the page listened.
  They wait for the sign-in now.
- The groups are dealt to the shards by their number of specs, not by the time they took: the counts are known without a
  run before, and the shards hold about the same.
- `scripts/bazel-web-cluster.test.ts` also compares the npm packages the specs, support files and configs import with the
  ones their component target declares. A missing one passes on a host that built more, and fails on a fresh runner.
