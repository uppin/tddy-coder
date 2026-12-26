# Snapshot release: every green master build is downloadable

**Product area:** Build
**Updated:** 2026-12-04
**Status:** Implemented — #snapshot 1/4–4/4 ([changesets](../../dev/changesets/): `2026-12-04-snapshot-test-binaries-by-profile`, `2026-12-04-snapshot-master-release-ci`, `2026-12-04-snapshot-publish`, `2026-12-04-snapshot-desktop-linux`)

## Summary

After every push to `master` whose required checks are green, GitHub carries a
**pre-release tagged `snapshot`** pointing at that commit, holding what
`./release` builds — for Linux x86_64 and Linux arm64 — plus the web bundle, a
`.deb` per architecture, the Linux desktop app, and a `SHA256SUMS`. The release
notes name the commit, the build time and every checksum. The previous
snapshot's assets are replaced in place, so the download URLs never change.

To make that snapshot mean something, master CI itself switches to release: it
builds release binaries, runs the Rust tests and the web tests against them,
and only then publishes. PR CI keeps building debug.

## Downloading

```
gh release download snapshot
# or, per asset:
https://github.com/uppin/tddy-coder/releases/download/snapshot/<asset>
```

## Assets

| Asset | Contents |
|---|---|
| `tddy-snapshot-<triple>.tar.gz` | every binary `./install` ships (read from `install`'s `INSTALLED_BINARIES`) plus `tddy-supervisor`, `install` itself, `daemon.yaml.production`, `supervisor.yaml.production`, `apparmor-tddy-daemon` |
| `tddy-snapshot-<deb arch>.deb` | `publish.sh`'s layout, built by `scripts/package-deb.sh`; package version `<crate version>~snapshot.<UTC yyyymmddHHMM>.<sha7>`, so apt orders snapshots by build time below the release they precede |
| `tddy-desktop-snapshot-<deb arch>.deb` | the Linux desktop app (Tauri, WebKitGTK 4.1 API) |
| `tddy-desktop-snapshot-<arch>.AppImage` | the same app, self-contained |
| `tddy-web-snapshot.tar.gz` | the `tddy-web` dashboard bundle |
| `SHA256SUMS` | checksums over all of the above |

Asset file names never contain the commit, so `/releases/download/snapshot/<asset>`
URLs stay stable; only the `.deb`'s *package version* does. The release notes
state the glibc floor of the command-line binaries, the newest glibc symbol any
of them requires (2.25 as of 2026-12-26; at most 2.31, the sysroot's) — each
of them ran on stock Ubuntu 22.04 and 24.04 — and that the desktop bundles need
22.04's glibc 2.35.

## What master CI builds

- `Rust build` / `Rust build (arm64)` build the shipped binaries with Bazel
  (`scripts/bazel-bins.sh`, `-c opt`), the same way `./release` does, and only
  the final binaries leave the job. They link against the system loader, so
  none of them needs a nix store path.
- `Rust tests`, `Rust e2e tests` and the web shards run against release
  binaries; suites resolve workspace binaries by profile, never by a literal
  `target/debug/` path.
- A check-less **cache feed** still compiles the debug workspace and test
  targets so PR runs restore warm caches. PR runs are unchanged.
- `Snapshot package (<triple>)` checks that the binaries are portable
  (`scripts/check-portable-binary.sh`, no rewriting, no nix), packs them and
  smoke-runs what the tarball holds; `Snapshot desktop (<triple>)` builds the desktop bundles.

## The desktop bundles

The desktop app links WebKitGTK/GTK, so it builds **outside the nix shell** on
`ubuntu-22.04` / `ubuntu-22.04-arm` with apt's `libwebkit2gtk-4.1-dev` (Tauri's
documented CI path): the `.deb` then depends on the distro's own
`libwebkit2gtk-4.1-0` and the AppImage bundles a coherent Ubuntu 22.04 stack. A
nix-linked build would need the host's WebKitGTK to match nix's ABI. The glibc
floor of the desktop assets is 22.04's 2.35. rustup's stable is the dev shell's
toolchain (`flake.nix` pins `rust-bin.stable.latest`), LiveKit's prebuilt
libwebrtc comes from the same Actions cache the other jobs use, and the
embedded dashboard is the Web workflow's `tddy-web-dist` artifact for the same
commit — the app carries the bundle the publisher ships, not a rebuild.

## What is checked before a publish

The publisher (`.github/workflows/snapshot.yml`) refuses to publish unless
every check of the ruleset's required set (`Rust lint`, `Rust build`,
`Rust tests`, `Web build`, `Web lint`, `Web tests shard 1/3..3/3`) plus the
packaging checks (`Snapshot package (<triple>)` and `Snapshot desktop
(<triple>)` per platform) concluded `success` on that SHA. A binary that does
not load, or a desktop bundle that does not build, fails the run and nothing is
published. Every decision the workflow makes lives in
`scripts/snapshot-release.ts`, pinned by `scripts/snapshot-release.test.ts` and
`scripts/snapshot-desktop.test.ts`.

## Publisher behaviour

Runs on `workflow_run` of CI and Web (completed, master only — never a PR, a
fork, or a dispatch on another branch), serialised (`snapshot-release`
concurrency, no cancellation). It force-moves the `snapshot` tag, uploads
assets with the same names (`--clobber`), deletes assets no longer produced,
rewrites the notes, and marks the release a pre-release. It never moves
`snapshot` backwards: if the current snapshot's commit is not an ancestor of
the new one, it does nothing. Only the publish job holds `contents: write` (and
`actions: read`, `checks: read`); the workflow default is `contents: read`. No
new secret.

A hand dispatch rehearses by default (`dry_run`): everything is computed —
decision, downloads, `SHA256SUMS`, notes — and uploaded into the run summary
only; `dry_run=false` publishes the latest green master push runs.

## Limits

- macOS is not built or shipped (follow-up).
- The VM test legs are not part of the gate.
- The desktop app's bundles are proven by building them; launching the Linux
  app (window, webview, IPC) stays unverified — see
  [the desktop TODO](../../dev/todo/2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md).

## References

- Changesets: `docs/dev/changesets/2026-12-04-snapshot-*.md`, one per stack node.
- [Continuous integration](../../dev/guides/ci.md) § Snapshot release — how to query, rehearse and download.
- [`./release`, `./install`, `publish.sh`](../../../release) — the shipped binary set is read from `install`'s `INSTALLED_BINARIES`; the `.deb` packaging is the shared `scripts/package-deb.sh`.
- [Tddy desktop app](../desktop/tddy-desktop-tauri.md) — the app the desktop bundles ship.
