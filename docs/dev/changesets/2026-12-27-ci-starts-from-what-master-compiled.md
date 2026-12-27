# 2026-12-27 — CI starts from what earlier runs compiled

- `Compile changed Rust code` starts from the newest cache entry of `master` and from that of its own pull request. It
  compiles only what neither holds, our own crates included.
- A pull request's entry is the sum of its runs: each saves what it started from and what it compiled, also when the
  compilation fails or is cancelled. Above 8 GB it drops what was used longest ago.
- A push to `master` compiles everything, so that its entry is whole. Its lint and tests still cover the change alone.
- A push to `master` is compared with the last commit whose run passed, not with the one before it. GitHub drops a
  waiting run when the next push comes, so the change of the dropped one was never tested on `master`.
- `scripts/bazel-results-cache.ts` reads a second directory (`--from`) and adds what is used of it to its own.
- The new job `Drop superseded compiled results` keeps one entry of `master` and one per open pull request
  (`scripts/bazel-cache.ts results-retention`).
