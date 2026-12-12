# PRD: Web-only PRs skip the Rust CI and run the TypeScript side against the master snapshot binaries

**Date**: 2026-12-12
**Work item**: n114 — "Web-only PRs skip the Rust CI and run the TypeScript side against the master snapshot binaries"
**Operator request**: "since we now have a working publishing of snapshot binaries on master builds, let's switch on workflow that if only the web is changed in the PR, it would skip all the rust part and use the snapshot binaries where the TS side is using rust. I'm speaking about the PR flow".

## Problem

Every ready-for-review PR pays the full Rust CI — lint, workspace build (two architectures),
~1,070 test binaries in sharded windows, e2e and LiveKit legs — even when the diff cannot change
a Rust outcome. A change confined to the web packages still waits on that whole run before its
`Web build` / `Web lint` / `Web tests` results mean anything, and its web shards additionally
compile `tddy-coder` and the `echo_server` example from source just to exec them.

## State A (today)

- `ci.yml` runs every Rust job on every built PR, whatever the diff. `web.yml`'s test shards
  cargo-build the Rust binaries their share needs (`tddy-coder`, `echo_server`) in the run's
  profile (debug on PRs).
- Master publishes a rolling `snapshot` release of the newest green master commit (release
  binaries, patchelf'd, smoke-proved on stock Ubuntu), but nothing in the PR flow consumes it.
- The snapshot tarball does not contain `echo_server`, so one of the two Rust binaries the web
  side execs has no snapshot source today.

## State B (wanted)

On a pull-request run whose diff is classified **web-only**:

1. Every Rust job in `ci.yml` is skipped; `Generated code` still runs. `Web build`, `Web lint`,
   `Web tests` shards and `Storybook build` run as today, except the shards stage the Rust
   binaries they exec from the **rolling snapshot release** instead of compiling them.
2. A diff classified **docs-only** takes a fast path: Rust jobs skipped, only `Generated code`
   and `Web lint` run; `Web build`, `Web tests` shards and `Storybook build` are skipped.
3. The snapshot tarball also carries `examples/echo_server`, so both exec'd binaries have a
   snapshot source.
4. If the snapshot release or the needed binary is missing, the web shard fails, naming what is
   missing. There is no fallback to compiling Rust — the operator refused fallbacks for this
   flow, and a silent compile would hide a broken snapshot pipeline behind a slow green.
5. Pushes to `master`, manual dispatches and any PR whose diff is not web-only or docs-only run
   exactly the CI they run today. Streak/stacked PRs classify against their PR base as usual.

## Decisions made by the operator (2026-12-12)

| Question | Decision |
|---|---|
| What counts as web-only | Strict allowlist, fail-closed (any unlisted path forces full CI), **plus** a docs-only fast path |
| Which snapshot | The rolling `snapshot` release (newest green master); add `echo_server` to the tarball; fail red when the snapshot is missing — no cargo-build fallback |
| Required checks | Skip the Rust jobs (a skipped required check counts as satisfied); keep `Generated code`; no new required check and no ruleset change |

## Acceptance criteria

- AC1: A PR touching only web-allowlisted paths reports the Rust checks as skipped, runs
  `Generated code` and the web checks, and its web shards exec snapshot binaries (proven by the
  classifier tests, the workflow-shape tests, and the PR's own CI once such a PR exists).
- AC2: A PR touching any Rust, proto, Cargo, toolchain or CI-machinery path runs the full CI it
  runs today, byte-for-byte in job selection.
- AC3: A docs-only PR runs only `Generated code` and `Web lint`; everything else is skipped.
- AC4: With the snapshot release unavailable, a web-only PR's affected shard fails naming the
  snapshot, and never falls back to a cargo build.
- AC5: The published snapshot tarball contains `examples/echo_server` beside the shipped
  binaries, so a master run still publishes a complete snapshot.
- AC6: Master pushes and dispatches are unchanged: release profile, snapshot publication, cache
  feeds and VM legs behave as before.

## Out of scope

- Changing which checks are required (ruleset/admin step), or adding a `Web-only CI` aggregator.
- macOS or Windows snapshot consumption — snapshots are Linux-only and PR runners are Linux.
- Closing `docs/dev/todo/2026-11-07-web-checks-ignore-the-rust-binaries-they-exec.md` (the
  inverse trigger gap); this change leaves it open and must not make it worse.
- Using snapshot binaries anywhere except the PR web shards (no local-dev or VM-leg switch).
