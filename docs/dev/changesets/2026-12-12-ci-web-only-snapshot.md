# 2026-12-12 — Web-only PRs skip Rust CI and run the web side on snapshot binaries

**Type:** Architecture Change

PR: [#1228](https://github.com/uppin/tddy-coder/pull/1228) (work item n114, streak `#ci-web-only` 1/1, standalone).

A pull request whose diff cannot change a Rust outcome no longer pays the Rust CI. The build gate
(`build-gate.yml`) decides a CI mode beside `build` and `profile` for every `pull_request` run,
with `scripts/ci-web-only.ts` classifying the PR's changed-file list:

- **`web-only`** — every changed path is a JS workspace package (the root `package.json`
  `workspaces` list, read and never restated) or a recognised web CI input, and at least one path
  is. Every Rust job in `ci.yml` and the VM suites skip — a skipped required check counts as
  satisfied, the operator's accepted trade — while `Generated code` and the web checks still run.
  The `Web tests` shards stage `tddy-coder` and `examples/echo_server` from the rolling
  `snapshot` release, verifying the tarball against its `SHA256SUMS` before anything execs it.
  There is no cargo-build fallback: a missing or incomplete snapshot fails the shard naming the
  release.
- **`docs-only`** — every changed path is `docs/**` or a `*.md` file. Only `Generated code` and
  `Web lint` run; `Web build`, the `Web tests` shards and `Storybook build` skip.
- **`full`** — anything the allowlist does not recognise, an empty diff, and every push to master
  or manual dispatch: today's job selection, profiles, caches and snapshot publication, byte for
  byte.

Fail-closed by design: any Rust crate path, `proto/`, `Cargo.*`, `flake.*`, the CI-machinery
workflows (`ci.yml`, `build-gate.yml`, `snapshot.yml`), `scripts/ci-*`, `scripts/snapshot-*`,
`install`, an unknown top-level path or an empty diff forces `full`. The classification is pinned
per trigger family by `scripts/ci-web-only.test.ts`.

The snapshot tarball now carries `examples/echo_server` beside the shipped set — staged from the
same release build in `ci.yml`'s release-set staging — so the asset the web side consumes is
complete. The version skew a web-only PR accepts (snapshot binaries possibly newer than its
base) is safe by construction of the allowlist: a web PR cannot change a proto, a Rust RPC or the
generated contract a binary serves, so the only skew left is the same direction master itself
tests after merge.

The modes, the snapshot consumption, the skew rule and how to read a skipped Rust check are
documented in [`docs/dev/guides/ci.md`](../../dev/guides/ci.md) § Web-only and docs-only PRs.
