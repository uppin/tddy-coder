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

To make that snapshot mean something, master CI itself switches to release: the
check `Release build` builds the release binaries, and the Bazel checks run the
Rust tests and lint on the same commit. PR CI keeps building debug.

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

- The check `Release build` (`release-e2e.yml`) builds the shipped binaries with
  Bazel (`scripts/bazel-bins.sh`, `-c opt`), the same way `./release` does, on
  both platforms, and only the final binaries leave the job. They link against
  the system loader, so none of them needs a nix store path. On a release run
  — every push to `master` — the same command builds the desktop app beside
  them, sharing their compiled crates and their cache.
- `Rust build (shipped)` (ci.yml) builds the deployment set (`dist`) the VM
  tests install, in the gate's profile.
- `Snapshot package (<triple>)` checks that the binaries are portable
  (`scripts/check-portable-binary.sh`, no rewriting, no nix), packs them and
  smoke-runs what the tarball holds; `Snapshot desktop (<triple>)` downloads the
  desktop app and wraps it in the bundles.

## The desktop bundles

The desktop app is built the way every other shipped binary is: the `Release
build` job has Bazel build the production target
(`//packages/tddy-desktop/src-tauri:tddy-desktop-production`, the `custom-protocol` build that
embeds the dashboard) against its own sysroot of pinned Ubuntu 22.04 packages with WebKitGTK 4.1
(`bazel/linux_desktop_sysroot.bzl`), in the same command and cache as the release binaries, and
uploads it as a 1-day artifact. `scripts/bundle-desktop.sh` then wraps the downloaded binary in
the `.deb` and the AppImage — `dpkg-deb`, `linuxdeploy` and its GTK plugin (downloaded on first
use, the releases tauri's own bundler fetches; CI keeps them in its cache) — and compiles nothing. The embedded dashboard is
the Bazel target `//packages/tddy-web:dist`, which the same build job uploads as the `tddy-web-dist`
artifact — the app carries the bundle the publisher ships, not a rebuild.

## What is checked before a publish

The publisher (`.github/workflows/snapshot.yml`) refuses to publish unless
every check of the ruleset's required set (`Rust lint`, `Rust build`,
`Rust tests`, `Generated code`), the check `Release build`, and the
packaging checks (`Snapshot package (<triple>)` and `Snapshot desktop
(<triple>)` per platform) concluded `success` on that SHA. A binary that does
not load, or a desktop bundle that does not build, fails the run and nothing is
published. Every decision the workflow makes lives in
`scripts/snapshot-release.ts`, pinned by `scripts/snapshot-release.test.ts` and
`scripts/snapshot-desktop.test.ts`.

## Publisher behaviour

Runs on `workflow_run` of CI, Bazel and Release and e2e (completed, master
only — never a
PR, a fork, or a dispatch on another branch); the run it publishes is the
release run (`release-e2e.yml`) of the same commit. Serialised (`snapshot-release`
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
